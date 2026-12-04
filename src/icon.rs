// The game icon, drawn in code at any size: an orange cog with a robot visor
// on a dark steel tile. Shared by the window icon (here) and the Windows `.exe`
// icon (`build.rs` includes this file), so it must only use `std`.

/// RGBA pixels, row-major, top row first.
pub fn pixels(size: u32) -> Vec<u8> {
    const SS: u32 = 4; // supersampling per axis
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    // -1..1, y down
                    let x = ((px * SS + sx) as f32 + 0.5) / (size * SS) as f32 * 2.0 - 1.0;
                    let y = ((py * SS + sy) as f32 + 0.5) / (size * SS) as f32 * 2.0 - 1.0;
                    if let Some(c) = sample(x, y) {
                        // premultiplied accumulation
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                        acc[3] += 1.0;
                    }
                }
            }
            let n = (SS * SS) as f32;
            let a = acc[3] / n;
            let un = |v: f32| if acc[3] > 0.0 { (v / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            out.extend_from_slice(&[un(acc[0]), un(acc[1]), un(acc[2]), (a * 255.0).round() as u8]);
        }
    }
    out
}

fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn rounded_box(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> bool {
    let qx = (x.abs() - hw + r).max(0.0);
    let qy = (y.abs() - hh + r).max(0.0);
    x.abs() <= hw && y.abs() <= hh && qx * qx + qy * qy <= r * r
}

/// Color of one sample point, or `None` if transparent.
fn sample(x: f32, y: f32) -> Option<[f32; 3]> {
    if !rounded_box(x, y, 0.96, 0.96, 0.26) {
        return None;
    }
    let t = (y + 1.0) / 2.0;
    let r = (x * x + y * y).sqrt();
    let ang = y.atan2(x) + std::f32::consts::PI / 8.0; // a tooth points straight up
    // Eight teeth, each a little under half the period wide.
    let phase = (ang / std::f32::consts::TAU * 8.0).rem_euclid(1.0);
    let tooth = (phase - 0.5).abs() < 0.2;
    let gear_r = if tooth { 0.80 } else { 0.62 };

    // Visor: glowing slot across the hub.
    if rounded_box(x, y - 0.02, 0.27, 0.085, 0.085) {
        return Some(lerp(hex(0xb8fff6), hex(0x3ad1c6), (y.abs() / 0.085).powf(0.7)));
    }
    if r < 0.38 {
        return Some(lerp(hex(0x2a2f38), hex(0x14171c), t));
    }
    // Thin dark ring between hub and cog body.
    if r < 0.43 {
        return Some(hex(0xb4561c));
    }
    if r < gear_r {
        return Some(lerp(hex(0xffb067), hex(0xe0621a), t));
    }
    // Background tile with a lighter rim.
    let rim = !rounded_box(x, y, 0.90, 0.90, 0.21);
    Some(if rim { lerp(hex(0x46505e), hex(0x262b33), t) } else { lerp(hex(0x2b313b), hex(0x171a20), t) })
}
