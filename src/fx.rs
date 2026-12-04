//! Purely visual effects. The simulation spawns them; the renderer draws them.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PKind {
    /// Short bright streak.
    Spark,
    /// Expanding, fading puff.
    Smoke,
    /// Tumbling metal bit with a little gravity.
    Debris,
    /// Soft glowing dot.
    Glow,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    /// Height above the floor (for debris arcs).
    pub z: f32,
    pub vz: f32,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub color: Color,
    pub kind: PKind,
}

#[derive(Clone, Debug)]
pub struct Ring {
    pub pos: Vec2,
    pub r0: f32,
    pub r1: f32,
    pub t: f32,
    pub max: f32,
    pub color: Color,
}

#[derive(Clone, Debug)]
pub struct Lightning {
    pub pts: Vec<Vec2>,
    pub life: f32,
    pub max: f32,
}

#[derive(Clone, Debug)]
pub struct Beam {
    pub a: Vec2,
    pub b: Vec2,
    pub life: f32,
    pub max: f32,
    pub color: Color,
}

#[derive(Clone, Debug)]
pub struct FloatText {
    pub pos: Vec2,
    pub text: String,
    pub life: f32,
    pub max: f32,
    pub color: Color,
    pub size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecalKind {
    Oil,
    Scorch,
    Scrap,
}

#[derive(Clone, Debug)]
pub struct Decal {
    pub pos: Vec2,
    pub r: f32,
    pub kind: DecalKind,
    pub seed: u32,
}

#[derive(Clone, Debug)]
pub struct Flash {
    pub pos: Vec2,
    pub dir: Vec2,
    pub life: f32,
    pub size: f32,
    pub color: Color,
}

const MAX_DECALS: usize = 260;
const MAX_PARTICLES: usize = 1600;

#[derive(Default)]
pub struct Fx {
    pub particles: Vec<Particle>,
    pub rings: Vec<Ring>,
    pub lightning: Vec<Lightning>,
    pub beams: Vec<Beam>,
    pub texts: Vec<FloatText>,
    pub decals: Vec<Decal>,
    pub flashes: Vec<Flash>,
    /// Full-screen white flash strength (0–1).
    pub screen_flash: f32,
}

fn rand_dir() -> Vec2 {
    Vec2::from_angle(gen_range(0.0, std::f32::consts::TAU))
}

impl Fx {
    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.life -= dt;
            p.pos += p.vel * dt;
            match p.kind {
                PKind::Spark => p.vel *= 0.86,
                PKind::Smoke => {
                    p.vel *= 0.94;
                    p.size += dt * 7.0;
                }
                PKind::Debris => {
                    p.vz -= 520.0 * dt;
                    p.z += p.vz * dt;
                    if p.z < 0.0 {
                        p.z = 0.0;
                        p.vz *= -0.35;
                        p.vel *= 0.6;
                    }
                }
                PKind::Glow => p.vel *= 0.9,
            }
        }
        self.particles.retain(|p| p.life > 0.0);
        if self.particles.len() > MAX_PARTICLES {
            let extra = self.particles.len() - MAX_PARTICLES;
            self.particles.drain(..extra);
        }
        for r in &mut self.rings {
            r.t += dt;
        }
        self.rings.retain(|r| r.t < r.max);
        for l in &mut self.lightning {
            l.life -= dt;
        }
        self.lightning.retain(|l| l.life > 0.0);
        for b in &mut self.beams {
            b.life -= dt;
        }
        self.beams.retain(|b| b.life > 0.0);
        for t in &mut self.texts {
            t.life -= dt;
            t.pos.y -= 26.0 * dt;
        }
        self.texts.retain(|t| t.life > 0.0);
        for f in &mut self.flashes {
            f.life -= dt;
        }
        self.flashes.retain(|f| f.life > 0.0);
        self.screen_flash = (self.screen_flash - dt * 3.0).max(0.0);
    }

    pub fn sparks(&mut self, pos: Vec2, dir: Vec2, n: usize, color: Color) {
        for _ in 0..n {
            let d = (dir.normalize_or_zero() * 0.8 + rand_dir()).normalize_or_zero();
            let life = gen_range(0.12, 0.3);
            self.particles.push(Particle { pos, vel: d * gen_range(90.0, 300.0), z: 0.0, vz: 0.0, life, max: life, size: gen_range(1.0, 2.2), color, kind: PKind::Spark });
        }
    }

    pub fn debris(&mut self, pos: Vec2, n: usize, color: Color) {
        for _ in 0..n {
            let life = gen_range(0.6, 1.2);
            self.particles.push(Particle {
                pos,
                vel: rand_dir() * gen_range(30.0, 140.0),
                z: gen_range(4.0, 16.0),
                vz: gen_range(60.0, 200.0),
                life,
                max: life,
                size: gen_range(2.0, 4.0),
                color,
                kind: PKind::Debris,
            });
        }
    }

    pub fn smoke(&mut self, pos: Vec2, n: usize, size: f32) {
        for _ in 0..n {
            let life = gen_range(0.5, 1.1);
            let g = gen_range(0.18, 0.32);
            self.particles.push(Particle {
                pos: pos + rand_dir() * gen_range(0.0, size * 0.5),
                vel: rand_dir() * gen_range(5.0, 40.0) + vec2(0.0, -18.0),
                z: 0.0,
                vz: 0.0,
                life,
                max: life,
                size: gen_range(size * 0.2, size * 0.4),
                color: Color::new(g, g, g + 0.02, 0.3),
                kind: PKind::Smoke,
            });
        }
    }

    pub fn glow(&mut self, pos: Vec2, vel: Vec2, size: f32, life: f32, color: Color) {
        self.particles.push(Particle { pos, vel, z: 0.0, vz: 0.0, life, max: life, size, color, kind: PKind::Glow });
    }

    pub fn ring(&mut self, pos: Vec2, r0: f32, r1: f32, max: f32, color: Color) {
        self.rings.push(Ring { pos, r0, r1, t: 0.0, max, color });
    }

    pub fn explosion(&mut self, pos: Vec2, radius: f32) {
        self.ring(pos, radius * 0.2, radius, 0.3, Color::from_hex(0xffd27a));
        for _ in 0..(radius / 3.0) as usize {
            let life = gen_range(0.2, 0.5);
            let c = if gen_range(0, 3) == 0 { Color::from_hex(0xfff1b0) } else { Color::from_hex(0xff8a3d) };
            self.particles.push(Particle {
                pos,
                vel: rand_dir() * gen_range(40.0, radius * 4.0),
                z: 0.0,
                vz: 0.0,
                life,
                max: life,
                size: gen_range(3.0, 7.0),
                color: c,
                kind: PKind::Glow,
            });
        }
        self.smoke(pos, (radius / 8.0) as usize, radius * 0.6);
        self.debris(pos, 6, Color::from_hex(0x4a4f57));
        self.decal(pos, radius * 0.45, DecalKind::Scorch);
        self.screen_flash = self.screen_flash.max(0.25);
    }

    pub fn lightning(&mut self, pts: &[Vec2]) {
        // Jag every segment once; the renderer redraws the same shape.
        let mut out = Vec::new();
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let n = ((b - a).length() / 14.0).ceil().max(2.0) as usize;
            let perp = (b - a).perp().normalize_or_zero();
            for i in 0..n {
                let t = i as f32 / n as f32;
                let j = if i == 0 { 0.0 } else { gen_range(-7.0, 7.0) };
                out.push(a.lerp(b, t) + perp * j);
            }
        }
        if let Some(l) = pts.last() {
            out.push(*l);
        }
        self.lightning.push(Lightning { pts: out, life: 0.14, max: 0.14 });
    }

    pub fn beam(&mut self, a: Vec2, b: Vec2, color: Color) {
        self.beams.push(Beam { a, b, life: 0.22, max: 0.22, color });
    }

    pub fn text(&mut self, pos: Vec2, text: impl Into<String>, color: Color, size: f32) {
        self.texts.push(FloatText { pos, text: text.into(), life: 1.0, max: 1.0, color, size });
    }

    pub fn flash(&mut self, pos: Vec2, dir: Vec2, size: f32, color: Color) {
        self.flashes.push(Flash { pos, dir, life: 0.06, size, color });
    }

    pub fn decal(&mut self, pos: Vec2, r: f32, kind: DecalKind) {
        self.decals.push(Decal { pos, r, kind, seed: gen_range(0, u32::MAX) });
        if self.decals.len() > MAX_DECALS {
            self.decals.remove(0);
        }
    }
}
