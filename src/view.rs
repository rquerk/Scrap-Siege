//! Virtual-canvas drawing helpers.
//!
//! Everything is laid out on a fixed 960 × 600 canvas and scaled (with
//! letterboxing) to the window, drawn directly at screen resolution so text
//! and lines stay crisp at any size.

use macroquad::prelude::*;

pub const VW: f32 = 960.0;
pub const VH: f32 = 600.0;
/// Height of the HUD strip above the arena.
pub const HUD_H: f32 = 56.0;

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub s: f32,
    pub ox: f32,
    pub oy: f32,
}

pub fn rgb(hex: u32) -> Color {
    Color::from_hex(hex)
}

pub fn rgba(hex: u32, a: f32) -> Color {
    Color { a, ..Color::from_hex(hex) }
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

pub fn shade(c: Color, f: f32) -> Color {
    Color::new((c.r * f).min(1.0), (c.g * f).min(1.0), (c.b * f).min(1.0), c.a)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

impl View {
    /// Fit the virtual canvas into the window.
    pub fn fit() -> View {
        let s = (screen_width() / VW).min(screen_height() / VH);
        View { s, ox: (screen_width() - VW * s) / 2.0, oy: (screen_height() - VH * s) / 2.0 }
    }

    /// The same view shifted by virtual pixels.
    pub fn offset(self, dx: f32, dy: f32) -> View {
        View { ox: self.ox + dx * self.s, oy: self.oy + dy * self.s, ..self }
    }

    pub fn p(self, v: Vec2) -> Vec2 {
        vec2(self.ox + v.x * self.s, self.oy + v.y * self.s)
    }

    pub fn rect(self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(self.ox + x * self.s, self.oy + y * self.s, w * self.s, h * self.s, c);
    }

    pub fn rect_lines(self, x: f32, y: f32, w: f32, h: f32, th: f32, c: Color) {
        draw_rectangle_lines(self.ox + x * self.s, self.oy + y * self.s, w * self.s, h * self.s, th * self.s, c);
    }

    /// Rectangle with rounded corners.
    pub fn rrect(self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        let r = r.min(w / 2.0).min(h / 2.0);
        if c.a < 1.0 {
            // Overlapping pieces would double up translucent colours.
            self.rect(x, y, w, h, c);
            return;
        }
        self.rect(x + r, y, w - 2.0 * r, h, c);
        self.rect(x, y + r, w, h - 2.0 * r, c);
        for (cx, cy) in [(x + r, y + r), (x + w - r, y + r), (x + r, y + h - r), (x + w - r, y + h - r)] {
            self.circle(cx, cy, r, c);
        }
    }

    pub fn circle(self, x: f32, y: f32, r: f32, c: Color) {
        draw_circle(self.ox + x * self.s, self.oy + y * self.s, r * self.s, c);
    }

    pub fn circle_lines(self, x: f32, y: f32, r: f32, th: f32, c: Color) {
        draw_circle_lines(self.ox + x * self.s, self.oy + y * self.s, r * self.s, th * self.s, c);
    }

    pub fn ellipse(self, x: f32, y: f32, rx: f32, ry: f32, c: Color) {
        let segs = 20;
        let ctr = self.p(vec2(x, y));
        let mut prev = self.p(vec2(x + rx, y));
        for i in 1..=segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            let next = self.p(vec2(x + rx * a.cos(), y + ry * a.sin()));
            draw_triangle(ctr, prev, next, c);
            prev = next;
        }
    }

    pub fn line(self, a: Vec2, b: Vec2, th: f32, c: Color) {
        let (pa, pb) = (self.p(a), self.p(b));
        draw_line(pa.x, pa.y, pb.x, pb.y, th * self.s, c);
    }

    pub fn tri(self, a: Vec2, b: Vec2, c: Vec2, col: Color) {
        draw_triangle(self.p(a), self.p(b), self.p(c), col);
    }

    pub fn poly(self, x: f32, y: f32, sides: u8, r: f32, rot_deg: f32, c: Color) {
        draw_poly(self.ox + x * self.s, self.oy + y * self.s, sides, r * self.s, rot_deg, c);
    }

    /// Quad from four corners (convex).
    pub fn quad(self, a: Vec2, b: Vec2, c: Vec2, d: Vec2, col: Color) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }

    /// Filled pie arc from angle `a0` sweeping `sweep` radians.
    pub fn arc(self, x: f32, y: f32, r: f32, th: f32, a0: f32, sweep: f32, c: Color) {
        let segs = ((sweep.abs() * 12.0) as usize).max(2);
        for i in 0..segs {
            let t0 = a0 + sweep * i as f32 / segs as f32;
            let t1 = a0 + sweep * (i + 1) as f32 / segs as f32;
            let p0 = vec2(x, y) + Vec2::from_angle(t0) * r;
            let p1 = vec2(x, y) + Vec2::from_angle(t1) * r;
            self.line(p0, p1, th, c);
        }
    }

    pub fn text_width(self, s: &str, size: f32) -> f32 {
        measure_text(s, None, (size * self.s).round().max(1.0) as u16, 1.0).width / self.s
    }

    pub fn text(self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        let fs = (size * self.s).round().max(1.0) as u16;
        draw_text_ex(s, self.ox + x * self.s, self.oy + y * self.s, TextParams { font_size: fs, color: c, ..Default::default() });
    }

    /// Text with a 1px dark drop shadow.
    pub fn text_sh(self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        self.text(s, x + 1.5, y + 1.5, size, Color::new(0.0, 0.0, 0.0, 0.6 * c.a));
        self.text(s, x, y, size, c);
    }

    pub fn text_center(self, s: &str, cx: f32, y: f32, size: f32, c: Color) {
        let w = self.text_width(s, size);
        self.text_sh(s, cx - w / 2.0, y, size, c);
    }

    pub fn text_right(self, s: &str, rx: f32, y: f32, size: f32, c: Color) {
        let w = self.text_width(s, size);
        self.text_sh(s, rx - w, y, size, c);
    }
}
