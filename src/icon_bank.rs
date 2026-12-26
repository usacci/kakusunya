use image::{DynamicImage, GenericImageView, RgbaImage};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatTheme {
    White,
    Black,
}

struct SpriteFrame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

pub struct IconBank {
    frames: HashMap<(CatTheme, u8), SpriteFrame>,
}

const WHITE_SHEET_BYTES: &[u8] = include_bytes!("../icon/white32.png");
const BLACK_SHEET_BYTES: &[u8] = include_bytes!("../icon/black32.png");
const FRAME_COUNT: u32 = 8;

fn slice_sheet_frames(img: &DynamicImage) -> Vec<RgbaImage> {
    let (sheet_w, sheet_h) = img.dimensions();
    if sheet_w == 0 || sheet_h == 0 {
        return Vec::new();
    }

    let layout = if sheet_w >= sheet_h && sheet_w % FRAME_COUNT == 0 {
        Some((FRAME_COUNT, 1))
    } else if sheet_h > sheet_w && sheet_h % FRAME_COUNT == 0 {
        Some((1, FRAME_COUNT))
    } else if sheet_w % 4 == 0 && sheet_h % 2 == 0 {
        Some((4, 2))
    } else if sheet_w % 2 == 0 && sheet_h % 4 == 0 {
        Some((2, 4))
    } else {
        None
    };

    let Some((cols, rows)) = layout else {
        return vec![img.to_rgba8(); FRAME_COUNT as usize];
    };

    let cell_w = sheet_w / cols;
    let cell_h = sheet_h / rows;
    let mut frames = Vec::with_capacity(FRAME_COUNT as usize);

    for idx in 0..FRAME_COUNT {
        let col = idx % cols;
        let row = idx / cols;
        frames.push(img.crop_imm(col * cell_w, row * cell_h, cell_w, cell_h).to_rgba8());
    }

    frames
}

impl IconBank {
    pub fn load() -> Result<Self, String> {
        let mut frames = HashMap::new();

        let sources = [
            (CatTheme::White, "icon/white32.png", WHITE_SHEET_BYTES),
            (CatTheme::Black, "icon/black32.png", BLACK_SHEET_BYTES),
        ];

        for (theme, label, bytes) in sources {
            let sheet = image::load_from_memory(bytes)
                .map_err(|e| format!("failed to decode {label}: {e}"))?;
            let sliced = slice_sheet_frames(&sheet);
            if sliced.is_empty() {
                return Err(format!("empty sprite frames for {label}"));
            }

            for (idx, frame_img) in sliced.into_iter().enumerate() {
                let frame_no = (idx + 1) as u8;
                let (width, height) = frame_img.dimensions();
                frames.insert(
                    (theme, frame_no),
                    SpriteFrame {
                        width,
                        height,
                        rgba: frame_img.into_raw(),
                    },
                );
            }
        }

        Ok(Self { frames })
    }

    pub fn get_rgba(&self, theme: CatTheme, frame_1based: u8) -> (&[u8], u32, u32) {
        self.frames
            .get(&(theme, frame_1based))
            .or_else(|| self.frames.get(&(theme, 1)))
            .map(|f| (f.rgba.as_slice(), f.width, f.height))
            .unwrap_or((&[], 0, 0))
    }
}