//! Draws the arena, everything in it, and the effects on top.

use macroquad::prelude::*;

use crate::arena::{Arena, H, PX_H, PX_W, TILE, Tile, W};
use crate::art;
use crate::fx::{DecalKind, PKind};
use crate::game::{Owner, ShotKind, World};
use crate::view::{View, alpha, mix, rgb, rgba, shade};

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn floor_base(arena_index: usize) -> (Color, Color) {
    // (floor, seam) per arena, so each room has its own mood.
    match arena_index {
        0 => (rgb(0x33373e), rgb(0x2a2d33)),
        1 => (rgb(0x262c36), rgb(0x1e232b)),
        2 => (rgb(0x3a3230), rgb(0x2e2725)),
        3 => (rgb(0x3c4044), rgb(0x313438)),
        _ => (rgb(0x2f3436), rgb(0x262a2c)),
    }
}

pub fn draw_floor(v: View, a: &Arena, glow: &[f32], t: f32) {
    let (base, seam) = floor_base(a.index);
    v.rect(0.0, 0.0, PX_W, PX_H, base);
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            let (px, py) = (x as f32 * TILE, y as f32 * TILE);
            match a.tile(x, y) {
                Tile::Floor => {
                    let h = hash(x, y);
                    let tint = 0.94 + (h % 9) as f32 * 0.012;
                    v.rect(px + 1.0, py + 1.0, TILE - 2.0, TILE - 2.0, shade(base, tint));
                    if h.is_multiple_of(7) {
                        // Bolt heads in the plate corners.
                        for (dx, dy) in [(4.0, 4.0), (TILE - 4.0, 4.0), (4.0, TILE - 4.0), (TILE - 4.0, TILE - 4.0)] {
                            v.circle(px + dx, py + dy, 1.2, shade(base, 1.25));
                        }
                    }
                    if h.is_multiple_of(23) {
                        v.rect(px + 6.0, py + 14.0, 20.0, 2.0, seam);
                    }
                }
                Tile::Grate => {
                    v.rect(px, py, TILE, TILE, shade(seam, 0.8));
                    for k in 0..4 {
                        let o = 4.0 + k as f32 * 8.0;
                        v.rect(px + o - 1.0, py + 1.0, 2.0, TILE - 2.0, shade(base, 1.08));
                        v.rect(px + 1.0, py + o - 1.0, TILE - 2.0, 2.0, shade(base, 1.08));
                    }
                }
                Tile::Hatch => {
                    let g = a.hatches.iter().position(|h| (*h - crate::arena::center(x, y)).length() < 1.0).map_or(0.0, |i| glow[i]);
                    v.rect(px, py, TILE, TILE, rgb(0x1c1c1e));
                    // Hazard frame.
                    for k in 0..8 {
                        let c = if k % 2 == 0 { rgb(0xf2c14e) } else { rgb(0x1a1a1a) };
                        v.rect(px + k as f32 * 4.0, py, 4.0, 3.0, c);
                        v.rect(px + k as f32 * 4.0, py + TILE - 3.0, 4.0, 3.0, c);
                    }
                    let pulse = 0.25 + 0.15 * (t * 3.0 + x as f32).sin() + g * 0.6;
                    v.rect(px + 3.0, py + 5.0, TILE - 6.0, TILE - 10.0, rgba(0xff3b30, pulse * 0.5));
                    v.rect(px + 6.0, py + 9.0, TILE - 12.0, TILE - 18.0, rgba(0xff8a3d, g * 0.6));
                }
                _ => {}
            }
        }
    }
    // Seams between floor plates.
    for x in 0..=W {
        v.rect(x as f32 * TILE - 0.5, 0.0, 1.0, PX_H, alpha(seam, 0.6));
    }
    for y in 0..=H {
        v.rect(0.0, y as f32 * TILE - 0.5, PX_W, 1.0, alpha(seam, 0.6));
    }
}

/// One raised tile: top face shifted up by its height, front face below.
fn draw_block(v: View, a: &Arena, x: i32, y: i32, t: f32) {
    let tile = a.tile(x, y);
    let h = tile.height();
    let (px, py) = (x as f32 * TILE, y as f32 * TILE);
    let below = a.tile(x, y + 1);
    let show_front = !(below.solid() && below.height() >= h);
    let (top, front) = match tile {
        Tile::Wall => (rgb(0x4a5260), rgb(0x2c3139)),
        Tile::Crate => (rgb(0xb07a2a), rgb(0x7a521b)),
        Tile::Machine => (rgb(0x3a4a5a), rgb(0x232c36)),
        Tile::Furnace => (rgb(0x4a2a20), rgb(0x301a14)),
        Tile::Conveyor => (rgb(0x2a2a2c), rgb(0x151517)),
        _ => return,
    };
    if show_front {
        v.rect(px, py + TILE - h, TILE, h, front);
        match tile {
            Tile::Wall => {
                v.rect(px + TILE / 2.0 - 0.5, py + TILE - h, 1.0, h, shade(front, 0.8));
                v.rect(px, py + TILE - 3.0, TILE, 3.0, rgb(0x1a1d22));
            }
            Tile::Machine => {
                let hsh = hash(x, y);
                for k in 0..3 {
                    let on = ((t * (1.0 + (hsh % 5) as f32 * 0.4) + k as f32 * 1.3 + hsh as f32 * 0.01).sin()) > 0.0;
                    let c = if (hsh >> k) & 1 == 0 { rgb(0x6fe36f) } else { rgb(0x4fc3ff) };
                    v.rect(px + 6.0 + k as f32 * 8.0, py + TILE - h + 6.0, 4.0, 2.0, if on { c } else { shade(c, 0.3) });
                }
                v.rect(px + 4.0, py + TILE - 7.0, TILE - 8.0, 2.0, shade(front, 0.7));
            }
            Tile::Furnace => {
                let glow = 0.6 + 0.4 * (t * 2.0 + x as f32 * 0.7).sin();
                v.rect(px + 3.0, py + TILE - h + 6.0, TILE - 6.0, 5.0, rgba(0xff7a2a, glow));
            }
            Tile::Crate => {
                v.line(vec2(px + 2.0, py + TILE - h + 2.0), vec2(px + TILE - 2.0, py + TILE - 2.0), 1.5, shade(front, 0.75));
            }
            _ => {}
        }
    }
    let ty = py - h;
    v.rect(px, ty, TILE, TILE, top);
    match tile {
        Tile::Wall => {
            // Light rim along open edges.
            let rim = shade(top, 1.3);
            if !a.solid(x, y - 1) {
                v.rect(px, ty, TILE, 2.0, rim);
            }
            if !a.solid(x - 1, y) {
                v.rect(px, ty, 2.0, TILE, rim);
            }
            if !a.solid(x + 1, y) {
                v.rect(px + TILE - 2.0, ty, 2.0, TILE, shade(top, 0.8));
            }
            if hash(x, y).is_multiple_of(5) {
                v.rect(px + 8.0, ty + 12.0, 16.0, 3.0, shade(top, 0.85));
            }
        }
        Tile::Crate => {
            v.rect_lines(px + 2.0, ty + 2.0, TILE - 4.0, TILE - 4.0, 2.0, shade(top, 0.7));
            v.line(vec2(px + 3.0, ty + 3.0), vec2(px + TILE - 3.0, ty + TILE - 3.0), 2.0, shade(top, 0.75));
            v.line(vec2(px + TILE - 3.0, ty + 3.0), vec2(px + 3.0, ty + TILE - 3.0), 2.0, shade(top, 0.75));
        }
        Tile::Machine => {
            for k in 0..4 {
                v.rect(px + 5.0, ty + 6.0 + k as f32 * 5.5, TILE - 10.0, 2.0, shade(top, 0.75));
            }
        }
        Tile::Furnace => {
            let glow = 0.5 + 0.5 * (t * 1.5 + x as f32 * 0.4).sin();
            v.rect(px + 4.0, ty + 4.0, TILE - 8.0, TILE - 8.0, mix(rgb(0xb8401a), rgb(0xffb347), glow * 0.6));
            v.rect(px + 8.0, ty + 8.0, TILE - 16.0, TILE - 16.0, rgba(0xfff1b0, 0.3 + glow * 0.4));
        }
        Tile::Conveyor => {
            let off = (t * 40.0) % 8.0;
            let mut k = -8.0 + off;
            while k < TILE {
                if k >= 0.0 {
                    v.rect(px + k, ty + 3.0, 2.0, TILE - 6.0, rgb(0x3d3d40));
                }
                k += 8.0;
            }
            if !a.solid(x, y - 1) {
                v.rect(px, ty, TILE, 2.0, rgb(0xf2c14e));
            }
            if !a.solid(x, y + 1) {
                v.rect(px, ty + TILE - 2.0, TILE, 2.0, rgb(0xf2c14e));
            }
        }
        _ => {}
    }
}

fn draw_decals(v: View, w: &World) {
    for d in &w.fx.decals {
        let s = d.seed;
        let o = |k: u32| ((s >> (k * 4)) % 16) as f32 / 16.0 - 0.5;
        match d.kind {
            DecalKind::Oil => {
                for k in 0..3 {
                    v.circle(d.pos.x + o(k) * d.r * 1.6, d.pos.y + o(k + 3) * d.r, d.r * (0.5 + 0.3 * o(k + 6).abs()), rgba(0x0b0c0e, 0.45));
                }
            }
            DecalKind::Scorch => {
                v.circle(d.pos.x, d.pos.y, d.r, rgba(0x000000, 0.28));
                v.circle(d.pos.x, d.pos.y, d.r * 0.6, rgba(0x000000, 0.25));
            }
            DecalKind::Scrap => {
                for k in 0..3 {
                    let p = d.pos + vec2(o(k) * d.r * 2.0, o(k + 2) * d.r);
                    v.rect(p.x, p.y, 3.0, 2.0, rgba(0x6b7480, 0.8));
                }
            }
        }
    }
}

enum Item {
    Block(i32, i32),
    Drum(usize),
    Pickup(usize),
    Sentry(usize),
    Robot(usize),
    Player(usize),
}

pub fn draw_world(v: View, w: &World) {
    let t = w.time;
    draw_floor(v, &w.arena, &w.hatch_glow, t);
    draw_decals(v, w);

    let mut items: Vec<(f32, Item)> = Vec::with_capacity(512);
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            if w.arena.solid(x, y) {
                items.push(((y + 1) as f32 * TILE - 0.1, Item::Block(x, y)));
            }
        }
    }
    for (k, d) in w.drums.iter().enumerate().filter(|(_, d)| d.alive) {
        items.push((d.pos.y, Item::Drum(k)));
    }
    for (k, p) in w.pickups.iter().enumerate() {
        items.push((p.pos.y - 1.0, Item::Pickup(k)));
    }
    for (k, s) in w.sentries.iter().enumerate() {
        items.push((s.pos.y, Item::Sentry(k)));
    }
    for (k, r) in w.robots.iter().enumerate() {
        items.push((r.pos.y, Item::Robot(k)));
    }
    for (k, p) in w.players.iter().enumerate() {
        // Downed players lie on the floor, under everyone standing.
        let key = if p.state == crate::game::PState::Up { p.pos.y } else { p.pos.y - 20.0 };
        items.push((key, Item::Player(k)));
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, it) in &items {
        match *it {
            Item::Block(x, y) => draw_block(v, &w.arena, x, y, t),
            Item::Drum(k) => art::draw_drum(v, &w.drums[k]),
            Item::Pickup(k) => art::draw_pickup(v, &w.pickups[k], t),
            Item::Sentry(k) => art::draw_sentry(v, &w.sentries[k], t),
            Item::Robot(k) => art::draw_robot(v, &w.robots[k], t),
            Item::Player(k) => art::draw_player(v, &w.players[k], t),
        }
    }
    draw_shots(v, w);
    draw_fx(v, w);
    // Player tags on top so nobody gets lost in a crowd.
    if w.coop() {
        for p in &w.players {
            if p.state == crate::game::PState::Up {
                let c = art::team_color(p.idx);
                v.text_center(&format!("P{}", p.idx + 1), p.pos.x, p.pos.y - 40.0, 12.0, alpha(c, 0.9));
            }
        }
    }
}

fn draw_shots(v: View, w: &World) {
    let lift = vec2(0.0, -14.0);
    for s in &w.shots {
        let p = s.pos + lift;
        let dir = s.vel.normalize_or_zero();
        match s.kind {
            ShotKind::Rivet => {
                v.line(p - dir * 8.0, p, 3.0, rgba(0xf2c14e, 0.6));
                v.circle(p.x, p.y, 2.5, rgb(0xfff1b0));
            }
            ShotKind::Nail => v.line(p - dir * 7.0, p, 1.6, rgb(0xe8edf5)),
            ShotKind::Pellet => {
                v.circle(p.x, p.y, 2.4, rgb(0xffb070));
                v.line(p - dir * 5.0, p, 1.5, rgba(0xe8833a, 0.6));
            }
            ShotKind::SentryRound => v.line(p - dir * 6.0, p, 2.0, rgb(0xb8ff8a)),
            ShotKind::Emp => {
                let q = s.pos + vec2(0.0, -6.0);
                v.ellipse(s.pos.x, s.pos.y, 4.0, 1.6, rgba(0x000000, 0.3));
                v.circle(q.x, q.y, 8.0, rgba(0x5cf2e0, 0.2));
                v.circle(q.x, q.y, 4.5, rgb(0x2e7d74));
                let a = Vec2::from_angle(w.time * 18.0) * 4.5;
                v.line(q - a, q + a, 1.5, rgb(0xd0fffa));
            }
            ShotKind::Bolt => {
                let c = if s.owner == Owner::Robot { 0xff5a3c } else { 0xffffff };
                v.circle(p.x, p.y, 8.0, rgba(c, 0.22));
                v.circle(p.x, p.y, 4.5, rgba(c, 0.8));
                v.circle(p.x, p.y, 2.2, rgb(0xfff0d0));
            }
        }
    }
}

fn draw_fx(v: View, w: &World) {
    let fx = &w.fx;
    for p in &fx.particles {
        let f = (p.life / p.max).clamp(0.0, 1.0);
        match p.kind {
            PKind::Spark => v.line(p.pos, p.pos - p.vel * 0.03, p.size, alpha(p.color, f)),
            PKind::Smoke => v.circle(p.pos.x, p.pos.y - 10.0, p.size, alpha(p.color, f)),
            PKind::Debris => {
                v.rect(p.pos.x - p.size / 2.0, p.pos.y - p.z - p.size / 2.0, p.size, p.size * 0.7, alpha(p.color, f.min(0.3) / 0.3));
            }
            PKind::Glow => {
                v.circle(p.pos.x, p.pos.y - 10.0, p.size * (0.5 + f), alpha(p.color, f * 0.9));
            }
        }
    }
    for r in &fx.rings {
        let f = r.t / r.max;
        let rad = r.r0 + (r.r1 - r.r0) * f.sqrt();
        v.circle_lines(r.pos.x, r.pos.y - 6.0, rad, 4.0 * (1.0 - f) + 1.0, alpha(r.color, 1.0 - f));
    }
    for l in &fx.lightning {
        let f = l.life / l.max;
        for k in 0..l.pts.len().saturating_sub(1) {
            v.line(l.pts[k], l.pts[k + 1], 6.0, rgba(0x7fd8ff, 0.35 * f));
        }
        for k in 0..l.pts.len().saturating_sub(1) {
            v.line(l.pts[k], l.pts[k + 1], 2.0, rgba(0xf0fbff, f));
        }
    }
    for b in &fx.beams {
        let f = b.life / b.max;
        v.line(b.a, b.b, 12.0 * f, alpha(b.color, 0.35 * f));
        v.line(b.a, b.b, 5.0 * f, alpha(b.color, 0.9 * f));
        v.line(b.a, b.b, 2.0, rgba(0xffffff, f));
    }
    for fl in &fx.flashes {
        let p = fl.pos + vec2(0.0, -12.0);
        v.circle(p.x, p.y, fl.size * 0.6, alpha(fl.color, 0.5));
        v.circle(p.x, p.y, fl.size * 0.3, rgba(0xffffff, 0.9));
        v.line(p, p + fl.dir * fl.size, 3.0, alpha(fl.color, 0.8));
    }
    for tx in &fx.texts {
        let f = (tx.life / tx.max).clamp(0.0, 1.0);
        v.text_center(&tx.text, tx.pos.x, tx.pos.y, tx.size, alpha(tx.color, f));
    }
}

/// Darkened arena edges for a bit of depth.
pub fn draw_vignette(v: View) {
    for k in 0..6 {
        let a = 0.05;
        let i = k as f32 * 10.0;
        v.rect(0.0, i, PX_W, 10.0, rgba(0x000000, a * (6 - k) as f32 / 2.0));
        v.rect(0.0, PX_H - i - 10.0, PX_W, 10.0, rgba(0x000000, a * (6 - k) as f32 / 2.0));
        v.rect(i, 0.0, 10.0, PX_H, rgba(0x000000, a * (6 - k) as f32 / 2.0));
        v.rect(PX_W - i - 10.0, 0.0, 10.0, PX_H, rgba(0x000000, a * (6 - k) as f32 / 2.0));
    }
}

/// Small top-down map for the arena picker.
pub fn draw_minimap(v: View, a: &Arena, x: f32, y: f32, cell: f32) {
    let (base, _) = floor_base(a.index);
    v.rect(x - 2.0, y - 2.0, W as f32 * cell + 4.0, H as f32 * cell + 4.0, rgb(0x0e1013));
    for ty in 0..H as i32 {
        for tx in 0..W as i32 {
            let c = match a.tile(tx, ty) {
                Tile::Floor => base,
                Tile::Grate => shade(base, 0.8),
                Tile::Hatch => rgb(0xd9443a),
                Tile::Wall => rgb(0x6a7384),
                Tile::Crate => rgb(0xb07a2a),
                Tile::Machine => rgb(0x4f6a85),
                Tile::Furnace => rgb(0xe0702a),
                Tile::Conveyor => rgb(0x8a8a40),
            };
            v.rect(x + tx as f32 * cell, y + ty as f32 * cell, cell, cell, c);
        }
    }
    for d in &a.drums {
        v.circle(x + d.x / TILE * cell, y + d.y / TILE * cell, cell * 0.4, rgb(0xff5a4e));
    }
    for (i, s) in a.player_spawns.iter().enumerate() {
        v.circle(x + s.x / TILE * cell, y + s.y / TILE * cell, cell * 0.5, art::team_color(i));
    }
}
