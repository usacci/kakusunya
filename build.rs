use image::ImageReader;
use std::env;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

fn build_multi_ico(png_paths: &[&str], out_ico: &PathBuf) {
    let mut entries: Vec<(u8, u8, Vec<u8>)> = Vec::new();

    for p in png_paths {
        let img = ImageReader::open(p)
            .unwrap_or_else(|e| panic!("failed to open {p}: {e}"))
            .decode()
            .unwrap_or_else(|e| panic!("failed to decode {p}: {e}"))
            .to_rgba8();

        let (w, h) = img.dimensions();
        let mut png_bytes: Vec<u8> = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
        image::ImageEncoder::write_image(
            encoder,
            img.as_raw(),
            w,
            h,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap_or_else(|e| panic!("failed to encode {p}: {e}"));

        let w_byte = if w >= 256 { 0 } else { w as u8 };
        let h_byte = if h >= 256 { 0 } else { h as u8 };
        entries.push((w_byte, h_byte, png_bytes));
    }

    let file = File::create(out_ico).expect("failed to create ico");
    let mut writer = BufWriter::new(file);

    // ICONDIR header
    writer.write_all(&0u16.to_le_bytes()).unwrap();
    writer.write_all(&1u16.to_le_bytes()).unwrap();
    writer.write_all(&(entries.len() as u16).to_le_bytes()).unwrap();

    let header_size = 6 + entries.len() * 16;
    let mut offset = header_size as u32;

    for (w, h, bytes) in &entries {
        writer.write_all(&[*w, *h, 0, 0]).unwrap(); // width, height, colorCount, reserved
        writer.write_all(&1u16.to_le_bytes()).unwrap(); // planes
        writer.write_all(&32u16.to_le_bytes()).unwrap(); // bitCount
        writer.write_all(&(bytes.len() as u32).to_le_bytes()).unwrap();
        writer.write_all(&offset.to_le_bytes()).unwrap();
        offset += bytes.len() as u32;
    }

    for (_, _, bytes) in &entries {
        writer.write_all(bytes).unwrap();
    }
    writer.flush().unwrap();
}

fn main() {
    let icon_files = [
        "icon/16.png",
        "icon/32.png",
        "icon/48.png",
        "icon/256.png",
    ];
    for f in &icon_files {
        println!("cargo:rerun-if-changed={f}");
    }
    println!("cargo:rerun-if-changed=icon/dark_ico.svg");
    println!("cargo:rerun-if-changed=icon/light_ico.svg");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico_path = out_dir.join("kakusunya.ico");
    build_multi_ico(&icon_files, &ico_path);

    let rc_path = out_dir.join("kakusunya.rc");
    let escaped = ico_path.display().to_string().replace('\\', "\\\\");
    std::fs::write(&rc_path, format!("1 ICON \"{escaped}\"\n")).unwrap();

    let _ = embed_resource::compile(&rc_path, embed_resource::NONE);
}