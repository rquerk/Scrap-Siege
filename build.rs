//! Embeds the game icon into Windows builds, so Explorer shows it on the `.exe`.
//! The icon is drawn by `src/icon.rs`. For the browser build it only sets a linker flag.

use std::path::Path;
use std::process::Command;

mod icon {
    include!("src/icon.rs");
}

const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// A `.ico` with one uncompressed 32-bit BMP image per size.
fn ico() -> Vec<u8> {
    let images: Vec<Vec<u8>> = SIZES.iter().map(|&s| bmp(s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * SIZES.len() as u32;
    for (s, img) in SIZES.iter().zip(&images) {
        let dim = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    out
}

fn bmp(size: u32) -> Vec<u8> {
    let rgba = icon::pixels(size);
    let mask_row = size.div_ceil(32) * 4;
    let mut out = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&(size as i32 * 2).to_le_bytes()); // colour + mask
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]); // no compression, sizes and palette unused
    for y in (0..size).rev() {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    out.resize(out.len() + (mask_row * size) as usize, 0); // AND mask: alpha does the work
    out
}

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    // Browser build: macroquad's audio (quad-snd) declares its JS functions without
    // `#[link(wasm_import_module = "env")]`, so the linker must leave them for the JS loader.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo::rustc-link-arg=--allow-undefined");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap();
    let out = Path::new(&out);
    std::fs::write(out.join("scrap-siege.ico"), ico()).unwrap();
    std::fs::write(out.join("icon.rc"), "1 ICON \"scrap-siege.ico\"\n").unwrap();

    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        println!("cargo:warning=icon not embedded: only the mingw (gnu) Windows target is set up");
        return;
    }
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| {
        let prefixed = "x86_64-w64-mingw32-windres";
        if Command::new(prefixed).arg("--version").output().is_ok() { prefixed.into() } else { "windres".into() }
    });
    let obj = out.join("icon.o");
    let status = Command::new(&windres)
        .current_dir(out)
        .args(["icon.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status();
    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", obj.display()),
        _ => println!("cargo:warning=icon not embedded: could not run {windres}"),
    }
}
