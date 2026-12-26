use crate::config::{CatThemeConfig, Config};
use crate::icon_bank::{CatTheme, IconBank};
use crate::overlay_preview;
use crate::taskbar;
use crate::tray::Tray;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::WindowsAndMessaging::HICON;

#[derive(Debug, Clone, Copy)]
struct Step {
    frame: u8,
    duration_ms: u32,
}

const CLOSE_STEPS: &[Step] = &[
    Step { frame: 1, duration_ms: 59_625 },
    Step { frame: 2, duration_ms: 125 },
    Step { frame: 1, duration_ms: 125 },
    Step { frame: 2, duration_ms: 125 },
];

const OPEN_STEPS: &[Step] = &[
    Step { frame: 3, duration_ms: 125 },
    Step { frame: 4, duration_ms: 125 },
    Step { frame: 5, duration_ms: 125 }, Step { frame: 6, duration_ms: 125 }, Step { frame: 7, duration_ms: 125 },
    Step { frame: 5, duration_ms: 125 }, Step { frame: 6, duration_ms: 125 }, Step { frame: 7, duration_ms: 125 },
    Step { frame: 5, duration_ms: 125 }, Step { frame: 6, duration_ms: 125 }, Step { frame: 7, duration_ms: 125 },
    Step { frame: 5, duration_ms: 125 }, Step { frame: 6, duration_ms: 125 }, Step { frame: 7, duration_ms: 125 },
    Step { frame: 5, duration_ms: 125 }, Step { frame: 6, duration_ms: 125 }, Step { frame: 7, duration_ms: 125 },
    Step { frame: 5, duration_ms: 125 }, Step { frame: 6, duration_ms: 125 }, Step { frame: 7, duration_ms: 125 },
    Step { frame: 5, duration_ms: 125 },
    Step { frame: 6, duration_ms: 125 },
    Step { frame: 4, duration_ms: 125 },
    Step { frame: 3, duration_ms: 125 },
];

const COOLDOWN_LOOP_STEPS: &[Step] = &[
    Step { frame: 1, duration_ms: 1_625 },
    Step { frame: 2, duration_ms: 125 },
    Step { frame: 1, duration_ms: 125 },
    Step { frame: 2, duration_ms: 125 },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    AutoDetected { alert_at: Instant },
    AutoAlerting { execute_at: Instant },
    ManualOpenPlaying,
    Cooldown {
        ends_at: Instant,
        overlay_active: bool,
        loop_index: usize,
        loop_next_at: Instant,
    },
}

pub struct App {
    pub config: Config,
    icons: IconBank,
    tray: Tray,
    tray_svg_icon: fn() -> HICON,
    state: State,
    self_updating_until: Option<Instant>,
    anim_playing_open: bool,
    overlay_animating: bool,
    anim_index: usize,
    anim_next_at: Instant,
    current_frame: u8,
}

impl App {
    pub fn new(icons: IconBank, tray: Tray, config: Config, tray_svg_icon: fn() -> HICON) -> Self {
        let now = Instant::now();
        let first = CLOSE_STEPS[0];
        let mut app = Self {
            config,
            icons,
            tray,
            tray_svg_icon,
            state: State::Idle,
            self_updating_until: None,
            anim_playing_open: false,
            overlay_animating: false,
            anim_index: 0,
            anim_next_at: now + Duration::from_millis(first.duration_ms as u64),
            current_frame: first.frame,
        };
        app.sync_tray_svg_icon();
        app
    }

    fn current_theme(&self) -> CatTheme {
        match self.config.cat_theme {
            CatThemeConfig::White => CatTheme::White,
            CatThemeConfig::Black => CatTheme::Black,
        }
    }

    fn notify_balloon(&self, message: &str) {
        if self.config.notifications_enabled {
            self.tray.show_balloon(message);
        }
    }

    pub fn sync_tray_svg_icon(&mut self) {
        let h = (self.tray_svg_icon)();
        if !h.is_null() {
            self.tray.set_icon(h);
        }
    }

    fn show_overlay_frame(&self, frame: u8, is_start: bool) {
        let (rgba, w, h) = self.icons.get_rgba(self.current_theme(), frame);
        if rgba.is_empty() || w == 0 || h == 0 {
            return;
        }
        if is_start {
            overlay_preview::show_scaled_rgba(rgba, w, h);
        } else {
            overlay_preview::update_scaled_rgba(rgba, w, h);
        }
    }

    fn apply_overlay(&self, is_start: bool) {
        if !self.overlay_animating {
            return;
        }
        self.show_overlay_frame(self.current_frame, is_start);
    }

    fn start_close_anim(&mut self, now: Instant) {
        self.anim_playing_open = false;
        self.overlay_animating = false;
        overlay_preview::hide_scaled_icon();
        self.anim_index = 0;
        let first = CLOSE_STEPS[0];
        self.current_frame = first.frame;
        self.sync_tray_svg_icon();
        self.anim_next_at = now + Duration::from_millis(first.duration_ms as u64);
    }

    fn start_open_anim(&mut self, now: Instant, show_overlay: bool) {
        self.anim_playing_open = true;
        self.overlay_animating = show_overlay;
        self.anim_index = 0;
        let first = OPEN_STEPS[0];
        self.current_frame = first.frame;
        self.sync_tray_svg_icon();
        self.apply_overlay(true);
        self.anim_next_at = now + Duration::from_millis(first.duration_ms as u64);
    }

    fn enter_cooldown(&mut self, now: Instant) {
        let first = COOLDOWN_LOOP_STEPS[0];
        self.state = State::Cooldown {
            ends_at: now + Duration::from_secs(10),
            overlay_active: false,
            loop_index: 0,
            loop_next_at: now + Duration::from_millis(first.duration_ms as u64),
        };
        self.anim_playing_open = false;
        self.overlay_animating = false;
        overlay_preview::hide_scaled_icon();
        self.current_frame = 8;
        self.sync_tray_svg_icon();
        self.tray.set_tip("ZZz…");
    }

    fn execute_autohide_on(&mut self, now: Instant) {
        self.self_updating_until = Some(now + Duration::from_millis(1200));
        taskbar::enable_autohide();
    }

    pub fn on_tray_settings_changed(&mut self) {
        self.sync_tray_svg_icon();

        let now = Instant::now();
        if let Some(until) = self.self_updating_until {
            if now < until {
                return;
            }
            self.self_updating_until = None;
        }

        if !self.config.monitoring_enabled
            || self.state != State::Idle
            || taskbar::is_autohide_enabled()
        {
            return;
        }

        self.state = State::AutoDetected {
            alert_at: now + Duration::from_secs(1),
        };
    }

    pub fn on_left_click(&mut self) {
        let now = Instant::now();

        if let State::Cooldown {
            ends_at,
            overlay_active,
            loop_index,
            loop_next_at,
        } = &mut self.state
        {
            if now >= *ends_at || *overlay_active {
                return;
            }

            let first = COOLDOWN_LOOP_STEPS[0];
            *overlay_active = true;
            *loop_index = 0;
            *loop_next_at = now + Duration::from_millis(first.duration_ms as u64);
            self.current_frame = first.frame;
            self.sync_tray_svg_icon();
            self.show_overlay_frame(first.frame, true);
            self.notify_balloon("ZZz…");
            return;
        }

        if self.state != State::Idle {
            return;
        }

        let autohide_on = taskbar::is_autohide_enabled();
        self.start_open_anim(now, true);
        self.state = State::ManualOpenPlaying;

        if autohide_on {
            self.notify_balloon("ニャー");
        } else {
            self.notify_balloon("カクスニャー");
            self.execute_autohide_on(now);
        }
    }

    pub fn toggle_monitoring(&mut self) {
        self.config.monitoring_enabled = !self.config.monitoring_enabled;
        self.config.save();

        let now = Instant::now();
        if matches!(
            self.state,
            State::AutoDetected { .. } | State::AutoAlerting { .. }
        ) && !self.config.monitoring_enabled
        {
            self.state = State::Idle;
            self.start_close_anim(now);
            self.tray.set_tip("カクスニャー");
        }
        self.sync_tray_svg_icon();
    }

    pub fn toggle_notifications(&mut self) {
        self.config.notifications_enabled = !self.config.notifications_enabled;
        self.config.save();
    }

    pub fn set_cat_theme(&mut self, theme: CatThemeConfig) {
        self.config.cat_theme = theme;
        self.config.save();
        self.sync_tray_svg_icon();
        if let State::Cooldown {
            overlay_active: true, ..
        } = self.state
        {
            self.show_overlay_frame(self.current_frame, false);
        } else {
            self.apply_overlay(false);
        }
    }

    pub fn on_tick(&mut self) {
        let now = Instant::now();

        enum TickAction {
            None,
            Alert,
            ExecuteAndCooldown,
            CooldownExpired,
            CooldownFrame { frame: u8 },
        }

        let action = match &mut self.state {
            State::AutoDetected { alert_at } if now >= *alert_at => TickAction::Alert,
            State::AutoAlerting { execute_at } if now >= *execute_at => {
                TickAction::ExecuteAndCooldown
            }
            State::Cooldown {
                ends_at,
                overlay_active,
                loop_index,
                loop_next_at,
            } => {
                if now >= *ends_at {
                    TickAction::CooldownExpired
                } else if *overlay_active && now >= *loop_next_at {
                    *loop_index = (*loop_index + 1) % COOLDOWN_LOOP_STEPS.len();
                    let step = COOLDOWN_LOOP_STEPS[*loop_index];
                    *loop_next_at = now + Duration::from_millis(step.duration_ms as u64);
                    TickAction::CooldownFrame { frame: step.frame }
                } else {
                    TickAction::None
                }
            }
            _ => TickAction::None,
        };

        match action {
            TickAction::None => {}
            TickAction::Alert => {
                let show_overlay = !taskbar::is_autohide_enabled();
                self.start_open_anim(now, show_overlay);
                self.notify_balloon("カクスニャー");
                self.state = State::AutoAlerting {
                    execute_at: now + Duration::from_secs(2),
                };
                return;
            }
            TickAction::ExecuteAndCooldown => {
                self.execute_autohide_on(now);
                self.enter_cooldown(now);
                return;
            }
            TickAction::CooldownExpired => {
                self.state = State::Idle;
                self.tray.set_tip("カクスニャー");
                self.start_close_anim(now);
                return;
            }
            TickAction::CooldownFrame { frame } => {
                self.current_frame = frame;
                self.sync_tray_svg_icon();
                self.show_overlay_frame(frame, false);
                return;
            }
        }

        if now < self.anim_next_at {
            return;
        }

        if self.anim_playing_open {
            if self.anim_index + 1 < OPEN_STEPS.len() {
                self.anim_index += 1;
                let step = OPEN_STEPS[self.anim_index];
                self.current_frame = step.frame;
                self.sync_tray_svg_icon();
                self.apply_overlay(false);
                self.anim_next_at = now + Duration::from_millis(step.duration_ms as u64);
            } else if self.state == State::ManualOpenPlaying {
                self.enter_cooldown(now);
            } else {
                self.start_close_anim(now);
            }
        } else {
            self.anim_index = (self.anim_index + 1) % CLOSE_STEPS.len();
            let step = CLOSE_STEPS[self.anim_index];
            self.current_frame = step.frame;
            self.sync_tray_svg_icon();
            self.anim_next_at = now + Duration::from_millis(step.duration_ms as u64);
        }
    }
}