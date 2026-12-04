//! Procedural character art: the human crew, the robots and props.
//! Positions are on the floor under the character; bodies are drawn upward.

use macroquad::prelude::*;

use crate::game::{Drum, PState, Pickup, PickupKind, Player, Robot, Sentry};
use crate::robots::RobotKind;
use crate::view::{View, alpha, mix, rgb, rgba, shade};
use crate::weapons::WeaponKind;

pub struct Look {
    pub name: &'static str,
    pub role: &'static str,
    skin: u32,
    hair: u32,
    gear: Gear,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gear {
    HardHat,
    Goggles,
    WeldMask,
    Headset,
}

pub const LOOKS: [Look; 4] = [
    Look { name: "Rook", role: "Rigger", skin: 0xc68b59, hair: 0x3b2a1e, gear: Gear::HardHat },
    Look { name: "Vega", role: "Pilot", skin: 0xf1c27d, hair: 0x6a3fa0, gear: Gear::Goggles },
    Look { name: "Bruno", role: "Welder", skin: 0x8d5524, hair: 0x2a1d14, gear: Gear::WeldMask },
    Look { name: "Mika", role: "Medic", skin: 0xffdbac, hair: 0xc0392b, gear: Gear::Headset },
];

pub fn team_color(idx: usize) -> Color {
    if idx == 0 { rgb(0xff9f43) } else { rgb(0x3ad6e0) }
}

fn suit_color(idx: usize) -> Color {
    if idx == 0 { rgb(0xc8641f) } else { rgb(0x1f8a94) }
}

fn weapon_shape(k: WeaponKind) -> (f32, f32, Color) {
    // (length, thickness, body colour)
    match k {
        WeaponKind::Rivet => (13.0, 4.0, rgb(0x5b6270)),
        WeaponKind::Nailer => (16.0, 4.5, rgb(0x8a929e)),
        WeaponKind::Scatter => (17.0, 6.0, rgb(0x7a4a2a)),
        WeaponKind::Arc => (16.0, 5.0, rgb(0x2b5d7a)),
        WeaponKind::Emp => (8.0, 7.0, rgb(0x2e7d74)),
        WeaponKind::Sentry => (9.0, 8.0, rgb(0x4d6b2f)),
        WeaponKind::Lance => (21.0, 5.0, rgb(0x5a3a8a)),
    }
}

fn shadow(v: View, p: Vec2, rx: f32) {
    v.ellipse(p.x, p.y, rx, rx * 0.4, rgba(0x000000, 0.35));
}

pub fn draw_player(v: View, p: &Player, t: f32) {
    let look = &LOOKS[p.look % LOOKS.len()];
    let pos = p.pos;
    let team = team_color(p.idx);
    if p.state != PState::Up {
        draw_downed(v, p, look, t);
        return;
    }
    // Team marker on the floor keeps players easy to tell apart.
    v.ellipse(pos.x, pos.y, 15.0, 6.0, alpha(team, 0.22));
    shadow(v, pos, 11.0);
    let blink = p.invuln > 0.0 && p.hurt <= 0.0 && (t * 20.0).sin() > 0.4;
    let fade = if blink { 0.55 } else { 1.0 };
    let suit = alpha(suit_color(p.idx), fade);
    let dark = shade(suit, 0.6);
    let moving = p.vel.length() > 5.0;
    let swing = if moving { (p.walk * 1.6).sin() * 3.0 } else { 0.0 };
    // Legs and boots.
    for (dx, s) in [(-4.5, swing), (4.5, -swing)] {
        v.rrect(pos.x + dx - 2.5, pos.y - 11.0 + s * 0.4, 5.0, 9.0 + s * 0.3, 2.0, dark);
        v.rrect(pos.x + dx - 3.0, pos.y - 4.0 + s * 0.5, 6.0, 4.0, 1.5, alpha(rgb(0x2a2a2e), fade));
    }
    let bob = if moving { (p.walk * 3.2).sin().abs() * 1.2 } else { (t * 2.0).sin() * 0.4 };
    let c = pos + vec2(0.0, -19.0 - bob);
    let aim = p.aim;
    let back = aim.y < -0.35;
    if back {
        draw_gun(v, p, c, fade);
    }
    // Torso: jumpsuit with a belt, zip and shoulder pads.
    v.rrect(c.x - 9.0, c.y - 8.0, 18.0, 16.0, 5.0, suit);
    v.rect(c.x - 9.0, c.y + 3.0, 18.0, 3.0, alpha(rgb(0x2a2420), fade));
    v.rect(c.x - 1.5, c.y + 3.5, 3.0, 2.0, alpha(rgb(0xd9b44a), fade));
    if !back {
        v.line(vec2(c.x, c.y - 7.0), vec2(c.x, c.y + 3.0), 1.0, alpha(shade(suit, 1.35), fade));
    }
    v.circle(c.x - 9.0, c.y - 5.0, 3.5, alpha(team, fade));
    v.circle(c.x + 9.0, c.y - 5.0, 3.5, alpha(team, fade));
    if back {
        // Tool pack on the back.
        v.rrect(c.x - 6.5, c.y - 6.0, 13.0, 11.0, 2.5, alpha(rgb(0x4a4f57), fade));
        v.rect(c.x - 4.0, c.y - 3.0, 8.0, 2.0, alpha(team, fade));
    }
    draw_head(v, look, c + vec2(aim.x * 1.5, -13.0), aim, back, fade, t);
    if !back {
        draw_gun(v, p, c, fade);
    }
    if p.hurt > 0.0 {
        v.circle(c.x, c.y - 4.0, 13.0, rgba(0xff4040, p.hurt * 0.35));
    }
    // Weapon-switch label.
    if p.switch_flash > 0.0 {
        let name = p.weapon().kind.spec().short;
        v.text_center(name, pos.x, pos.y - 46.0, 13.0, alpha(WHITE, p.switch_flash.min(1.0)));
    }
}

fn draw_head(v: View, look: &Look, h: Vec2, aim: Vec2, back: bool, fade: f32, t: f32) {
    let skin = alpha(rgb(look.skin), fade);
    let hair = alpha(rgb(look.hair), fade);
    match look.gear {
        Gear::HardHat => {
            v.circle(h.x, h.y, 7.5, skin);
            if !back {
                draw_face(v, h, aim, fade);
            }
            let hat = alpha(rgb(0xf2c14e), fade);
            v.circle(h.x, h.y - 3.0, 7.5, hat);
            v.rect(h.x - 9.0, h.y - 2.5, 18.0, 2.5, alpha(rgb(0xd9a62e), fade));
            v.rect(h.x - 1.0, h.y - 10.0, 2.0, 7.0, alpha(rgb(0xffe08a), fade));
        }
        Gear::Goggles => {
            // Ponytail swings behind the head.
            let tail = h - aim * 6.0 + vec2(0.0, 2.0 + (t * 4.0).sin());
            v.circle(tail.x, tail.y, 3.5, hair);
            v.circle(h.x, h.y, 7.5, hair);
            if !back {
                v.circle(h.x + aim.x * 1.5, h.y + 1.5, 6.0, skin);
                draw_face(v, h, aim, fade);
            }
            let band = h + vec2(0.0, -2.0);
            v.rect(band.x - 7.5, band.y - 1.5, 15.0, 3.0, alpha(rgb(0x2b2f36), fade));
            if !back {
                for dx in [-3.0, 3.0] {
                    v.circle(band.x + dx + aim.x * 2.0, band.y, 2.6, alpha(rgb(0x7fd8ff), fade));
                }
            }
        }
        Gear::WeldMask => {
            v.circle(h.x, h.y, 7.5, skin);
            v.circle(h.x, h.y - 4.0, 6.0, alpha(shade(rgb(look.skin), 0.85), fade));
            if !back {
                draw_face(v, h, aim, fade);
                // Stubble.
                v.rect(h.x - 4.0 + aim.x * 2.0, h.y + 3.5, 8.0, 2.0, alpha(hair, 0.6));
            }
            // Welding mask flipped up on the forehead.
            v.rrect(h.x - 7.0, h.y - 11.0, 14.0, 6.0, 2.0, alpha(rgb(0x5b6270), fade));
            v.rect(h.x - 4.0, h.y - 9.5, 8.0, 2.5, alpha(rgb(0x1d3b2a), fade));
        }
        Gear::Headset => {
            v.circle(h.x, h.y, 7.5, hair);
            if !back {
                v.circle(h.x + aim.x * 1.5, h.y + 2.0, 6.0, skin);
                draw_face(v, h, aim, fade);
                v.rect(h.x - 6.0 + aim.x * 1.5, h.y - 4.0, 12.0, 3.0, hair);
            }
            let ear = if aim.x >= 0.0 { -1.0 } else { 1.0 };
            let e = h + vec2(ear * 7.0, 0.5);
            v.line(vec2(h.x - 7.0, h.y - 2.0), vec2(h.x + 7.0, h.y - 2.0), 1.5, alpha(rgb(0x2b2f36), fade));
            v.circle(e.x, e.y, 2.8, alpha(rgb(0x2b2f36), fade));
            if !back {
                v.line(e, e + vec2(-ear * 5.0, 5.0), 1.2, alpha(rgb(0x2b2f36), fade));
                v.circle(h.x + 8.0, h.y - 7.0, 2.0, alpha(rgb(0xff6b6b), fade));
            }
        }
    }
}

fn draw_face(v: View, h: Vec2, aim: Vec2, fade: f32) {
    let f = h + vec2(aim.x * 2.5, 1.0 + aim.y.max(0.0));
    let eye = alpha(rgb(0x1a1a1a), fade);
    v.circle(f.x - 2.5, f.y, 1.1, eye);
    v.circle(f.x + 2.5, f.y, 1.1, eye);
}

fn draw_gun(v: View, p: &Player, c: Vec2, fade: f32) {
    let k = p.weapon().kind;
    let (len, th, body) = weapon_shape(k);
    let aim = p.aim;
    let base = c + vec2(0.0, 2.0) + aim * (4.0 - p.recoil * 2.5);
    let tip = base + aim * len;
    v.line(base, tip, th, alpha(body, fade));
    v.line(tip - aim * 3.0, tip, th * 0.7, alpha(k.spec().color, fade));
    let skin = alpha(rgb(LOOKS[p.look % LOOKS.len()].skin), fade);
    v.circle(base.x, base.y, 2.6, skin);
    let fore = base + aim * (len * 0.55);
    v.circle(fore.x, fore.y, 2.4, skin);
}

fn draw_downed(v: View, p: &Player, look: &Look, t: f32) {
    let pos = p.pos;
    if p.state == PState::Out {
        // Knocked out: just a dim marker until the next wave.
        v.ellipse(pos.x, pos.y, 12.0, 5.0, rgba(0x000000, 0.4));
        v.text_center("OUT", pos.x, pos.y - 8.0, 12.0, rgba(0xbbbbbb, 0.7));
        return;
    }
    let pulse = 0.5 + 0.5 * (t * 6.0).sin();
    v.ellipse(pos.x, pos.y, 22.0, 9.0, rgba(0xff3b30, 0.15 + 0.15 * pulse));
    shadow(v, pos, 16.0);
    let suit = suit_color(p.idx);
    v.rrect(pos.x - 15.0, pos.y - 10.0, 22.0, 10.0, 4.0, suit);
    v.rect(pos.x - 4.0, pos.y - 10.0, 3.0, 10.0, rgb(0x2a2420));
    v.circle(pos.x + 11.0, pos.y - 6.0, 6.0, rgb(look.skin));
    v.circle(pos.x + 12.0, pos.y - 8.0, 5.0, rgb(look.hair));
    // Bleed-out ring and revive progress.
    let bleed = (p.bleed / 20.0).clamp(0.0, 1.0);
    v.arc(pos.x, pos.y - 8.0, 24.0, 2.0, -std::f32::consts::FRAC_PI_2, std::f32::consts::TAU * bleed, rgba(0xff5a4e, 0.8));
    if p.revive > 0.0 {
        let f = (p.revive / 2.4).clamp(0.0, 1.0);
        v.arc(pos.x, pos.y - 8.0, 19.0, 4.0, -std::f32::consts::FRAC_PI_2, std::f32::consts::TAU * f, rgb(0x6fe3a1));
    }
    v.text_center("REVIVE ME", pos.x, pos.y - 38.0, 12.0, alpha(rgb(0xffb0a8), 0.6 + 0.4 * pulse));
}

fn eye_color(r: &Robot, base: u32) -> Color {
    if r.stun > 0.0 { rgb(0x7fd8ff) } else { rgb(base) }
}

pub fn draw_robot(v: View, r: &Robot, t: f32) {
    let pos = r.pos;
    shadow(v, pos, r.radius * 1.1);
    let f = r.facing;
    let back = f.y < -0.4;
    let walk = r.anim * if r.stun > 0.0 { 0.0 } else { 10.0 };
    match r.kind {
        RobotKind::Grunt => {
            let metal = rgb(0x6b7480);
            for (dx, ph) in [(-5.0, 0.0), (5.0, std::f32::consts::PI)] {
                let s = (walk + ph).sin() * 2.5;
                v.rect(pos.x + dx - 2.0, pos.y - 12.0 + s * 0.3, 4.0, 10.0, rgb(0x3a4048));
                v.rrect(pos.x + dx - 3.5, pos.y - 4.0 + s * 0.4, 7.0, 4.0, 1.0, rgb(0x2b2f36));
            }
            let c = pos + vec2(0.0, -20.0 + (walk * 2.0).sin().abs() * 0.8);
            let reach = r.attack_anim * 9.0;
            let arm = |side: f32| {
                let sh = c + vec2(side * 12.0, -2.0);
                let hand = sh + f * (7.0 + reach) + vec2(0.0, 6.0);
                v.line(sh, hand, 4.0, rgb(0x4a525c));
                v.circle(hand.x, hand.y, 3.5, rgb(0x8a939e));
            };
            if back {
                arm(-1.0);
                arm(1.0);
            }
            v.rrect(c.x - 12.0, c.y - 9.0, 24.0, 18.0, 4.0, metal);
            v.rect(c.x - 12.0, c.y + 4.0, 24.0, 5.0, rgb(0x4a525c));
            for dx in [-8.0, 8.0] {
                v.circle(c.x + dx, c.y - 5.0, 1.2, rgb(0x9aa3ad));
            }
            if !back {
                let glow = 0.6 + 0.4 * (t * 5.0 + r.anim).sin();
                v.circle(c.x, c.y, 3.0, alpha(eye_color(r, 0xff3b30), glow));
            }
            let h = c + vec2(f.x * 2.0, -12.0);
            v.circle(h.x, h.y, 7.0, rgb(0x8a939e));
            v.rect(h.x - 7.0, h.y, 14.0, 3.0, rgb(0x6b7480));
            if !back {
                v.rect(h.x - 5.0 + f.x * 2.0, h.y - 2.5, 10.0, 3.0, eye_color(r, 0xff3b30));
                v.rect(h.x - 6.0 + f.x * 2.0, h.y - 3.5, 12.0, 5.0, alpha(eye_color(r, 0xff3b30), 0.25));
            }
            if !back {
                arm(-1.0);
                arm(1.0);
            }
        }
        RobotKind::Skitter => {
            let c = pos + vec2(0.0, -8.0);
            for k in 0..4 {
                let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
                let d = Vec2::from_angle(a);
                let wig = (walk * 1.6 + k as f32 * 1.7).sin() * 2.5;
                let knee = c + d * 8.0 + vec2(0.0, -5.0);
                let foot = c + d * 12.0 + vec2(wig * d.y, 7.0 + wig * 0.3);
                v.line(c, knee, 1.8, rgb(0x2b2f36));
                v.line(knee, foot, 1.5, rgb(0x2b2f36));
            }
            v.circle(c.x, c.y, 7.0, rgb(0x3b3f46));
            v.circle(c.x, c.y - 1.5, 5.0, rgb(0x5a606a));
            let e = c + f * 3.0 + vec2(0.0, -1.0);
            v.circle(e.x, e.y, 4.0, alpha(eye_color(r, 0xff3b30), 0.25));
            v.circle(e.x, e.y, 2.2, eye_color(r, 0xff5a4e));
        }
        RobotKind::Gunner => {
            for k in 0..3 {
                let a = k as f32 * 2.1 + 0.5;
                let foot = pos + Vec2::from_angle(a) * vec2(11.0, 4.0);
                v.line(pos + vec2(0.0, -14.0), foot, 2.5, rgb(0x3a4048));
            }
            let c = pos + vec2(0.0, -20.0);
            let barrel = |v: View| {
                let base = c + f * 4.0;
                let tip = base + f * (18.0 - r.attack_anim * 4.0);
                v.line(base, tip, 6.0, rgb(0x2b2f36));
                v.line(tip - f * 3.0, tip, 7.0, rgb(0x4a525c));
                if r.attack_anim > 0.6 {
                    v.circle(tip.x, tip.y, 5.0, rgba(0xff8a3d, r.attack_anim - 0.4));
                }
            };
            if back {
                barrel(v);
            }
            v.poly(c.x, c.y, 6, 12.0, 30.0, rgb(0x5d6b7a));
            v.poly(c.x, c.y - 1.5, 6, 8.5, 30.0, rgb(0x76859a));
            if !back {
                let e = c + f * 4.0 + vec2(0.0, -2.0);
                v.circle(e.x, e.y, 5.0, alpha(eye_color(r, 0xffd23f), 0.3));
                v.circle(e.x, e.y, 2.8, eye_color(r, 0xffd23f));
                barrel(v);
            }
        }
        RobotKind::Bomber => {
            let c = pos + vec2(0.0, -11.0);
            let fuse = r.fuse.unwrap_or(1.0);
            let armed = r.fuse.is_some();
            let body = if armed && (t * 30.0).sin() > 0.0 { rgb(0x7a2a24) } else { rgb(0x3a3d42) };
            v.circle(c.x, c.y, 11.0, body);
            // Rolling hazard band.
            let roll = (walk * 0.7).rem_euclid(1.0);
            v.rect(c.x - 10.5, c.y - 2.5, 21.0, 5.0, rgb(0xf2a03d));
            for k in 0..4 {
                let x = c.x - 10.5 + ((k as f32 + roll) * 6.0).rem_euclid(21.0);
                v.rect(x, c.y - 2.5, 2.5, 5.0, rgb(0x1a1a1a));
            }
            v.circle(c.x - 3.0, c.y - 5.0, 3.0, rgba(0xffffff, 0.15));
            let rate = if armed { 25.0 / fuse.max(0.1) } else { 4.0 };
            let on = (t * rate).sin() > 0.0;
            v.circle(c.x, c.y - 11.0, 2.5, if on { eye_color(r, 0xff3b30) } else { rgb(0x5a1a14) });
            if on {
                v.circle(c.x, c.y - 11.0, 6.0, rgba(0xff3b30, 0.25));
            }
        }
        RobotKind::Juggernaut => {
            // Treads.
            for side in [-1.0, 1.0] {
                let x = pos.x + side * 20.0 - 7.0;
                v.rrect(x, pos.y - 24.0, 14.0, 26.0, 3.0, rgb(0x2b2f36));
                for k in 0..5 {
                    let y = pos.y - 24.0 + ((k as f32 * 5.5 + walk * 0.5) % 26.0);
                    v.rect(x + 1.0, y, 12.0, 1.5, rgb(0x4a525c));
                }
            }
            let c = pos + vec2(0.0, -36.0 + r.attack_anim * 3.0);
            let cannon = |side: f32| {
                let base = c + vec2(side * 20.0, -12.0);
                v.rrect(base.x - 6.0, base.y - 5.0, 12.0, 10.0, 2.0, rgb(0x3a3f47));
                v.line(base, base + f * 16.0, 5.0, rgb(0x2b2f36));
            };
            if back {
                cannon(-1.0);
                cannon(1.0);
            }
            v.rrect(c.x - 24.0, c.y - 17.0, 48.0, 34.0, 7.0, rgb(0x555c66));
            v.rrect(c.x - 20.0, c.y + 6.0, 40.0, 8.0, 3.0, rgb(0x41474f));
            for k in 0..4 {
                v.rect(c.x - 18.0 + k as f32 * 11.0, c.y + 8.0, 6.0, 4.0, rgb(0xf2a03d));
            }
            if !back {
                let pulse = 0.6 + 0.4 * (t * 4.0).sin();
                v.circle(c.x, c.y - 2.0, 11.0, rgba(0xff3b30, 0.25 * pulse));
                v.circle(c.x, c.y - 2.0, 7.0, alpha(eye_color(r, 0xff3b30), pulse));
            }
            let h = c + vec2(f.x * 3.0, -22.0);
            v.rrect(h.x - 10.0, h.y - 6.0, 20.0, 12.0, 3.0, rgb(0x6b7480));
            if !back {
                for dx in [-5.0, 0.0, 5.0] {
                    v.circle(h.x + dx + f.x * 2.0, h.y, 1.8, eye_color(r, 0xff5a4e));
                }
            }
            if !back {
                cannon(-1.0);
                cannon(1.0);
            }
        }
    }
    let body_y = match r.kind {
        RobotKind::Juggernaut => 36.0,
        RobotKind::Skitter => 8.0,
        _ => 18.0,
    };
    if r.flash > 0.0 {
        v.circle(pos.x, pos.y - body_y, r.radius + 2.0, rgba(0xffffff, (r.flash / 0.08) * 0.55));
    }
    if r.stun > 0.0 {
        for k in 0..3 {
            let a = t * 6.0 + k as f32 * 2.1;
            let p = pos + vec2(0.0, -body_y - r.radius) + Vec2::from_angle(a) * vec2(r.radius, 3.0);
            v.circle(p.x, p.y, 1.8, rgb(0x7fd8ff));
        }
    }
    // Health bar once damaged (not for the boss, which gets a HUD bar).
    if r.kind != RobotKind::Juggernaut && r.hp < r.max_hp {
        let w = r.radius * 2.0;
        let y = pos.y - body_y - r.radius - 12.0;
        v.rect(pos.x - w / 2.0, y, w, 3.0, rgba(0x000000, 0.5));
        v.rect(pos.x - w / 2.0, y, w * (r.hp / r.max_hp).max(0.0), 3.0, rgb(0xff6b4a));
    }
}

pub fn draw_sentry(v: View, s: &Sentry, t: f32) {
    let pos = s.pos;
    shadow(v, pos, 10.0);
    for k in 0..3 {
        let foot = pos + Vec2::from_angle(k as f32 * 2.1 + 1.0) * vec2(10.0, 4.0);
        v.line(pos + vec2(0.0, -8.0), foot, 2.0, rgb(0x3d4a2f));
    }
    let c = pos + vec2(0.0, -13.0);
    let tip = c + s.aim * (14.0 - s.recoil * 3.0);
    if s.aim.y < 0.0 {
        v.line(c, tip, 4.0, rgb(0x2b2f36));
    }
    v.circle(c.x, c.y, 7.0, rgb(0x5a7a3a));
    v.circle(c.x, c.y - 1.5, 4.5, rgb(0x9be15d));
    if s.aim.y >= 0.0 {
        v.line(c, tip, 4.0, rgb(0x2b2f36));
    }
    let team = team_color(s.owner);
    let on = (t * 3.0).sin() > -0.2;
    v.circle(c.x, c.y - 1.5, 1.8, if on { team } else { shade(team, 0.4) });
    let f = (s.life / s.max_life).clamp(0.0, 1.0);
    v.rect(pos.x - 9.0, pos.y - 26.0, 18.0, 2.0, rgba(0x000000, 0.5));
    v.rect(pos.x - 9.0, pos.y - 26.0, 18.0 * f, 2.0, rgb(0x9be15d));
}

pub fn draw_drum(v: View, d: &Drum) {
    let p = d.pos;
    shadow(v, p, 11.0);
    let body = mix(rgb(0xb8322a), WHITE, d.flash * 0.6);
    v.rect(p.x - 10.0, p.y - 22.0, 20.0, 21.0, body);
    v.ellipse(p.x, p.y - 1.0, 10.0, 3.5, shade(body, 0.8));
    v.rect(p.x - 10.0, p.y - 15.0, 20.0, 4.0, rgb(0xf2c14e));
    for k in 0..3 {
        v.tri(vec2(p.x - 9.0 + k as f32 * 7.0, p.y - 11.0), vec2(p.x - 6.0 + k as f32 * 7.0, p.y - 15.0), vec2(p.x - 4.0 + k as f32 * 7.0, p.y - 11.0), rgb(0x1a1a1a));
    }
    v.ellipse(p.x, p.y - 22.0, 10.0, 3.5, shade(body, 1.25));
    v.circle(p.x + 4.0, p.y - 22.0, 1.5, rgb(0x5a1a14));
}

pub fn draw_pickup(v: View, pk: &Pickup, t: f32) {
    if pk.life < 3.0 && (t * 10.0).sin() > 0.3 {
        return;
    }
    let bob = (t * 5.0 + pk.pos.x * 0.1).sin() * 2.0;
    let p = pk.pos;
    v.ellipse(p.x, p.y, 5.0, 2.0, rgba(0x000000, 0.3));
    let c = p + vec2(0.0, -7.0 + bob);
    match pk.kind {
        PickupKind::Scrap(_) => {
            v.poly(c.x, c.y, 8, 5.0, t * 90.0, rgb(0xd9b44a));
            v.circle(c.x, c.y, 2.0, rgb(0x6b5418));
        }
        PickupKind::Ammo => {
            v.circle(c.x, c.y, 9.0, rgba(0x9be15d, 0.2));
            v.rrect(c.x - 6.0, c.y - 4.5, 12.0, 9.0, 1.5, rgb(0x4caf50));
            for dx in [-3.0, 0.0, 3.0] {
                v.rect(c.x + dx - 0.75, c.y - 3.0, 1.5, 5.0, rgb(0xf2c14e));
            }
        }
        PickupKind::Health => {
            v.circle(c.x, c.y, 9.0, rgba(0xff6b6b, 0.2));
            v.rrect(c.x - 6.0, c.y - 5.0, 12.0, 10.0, 2.0, rgb(0xf4f4f4));
            v.rect(c.x - 1.5, c.y - 3.5, 3.0, 7.0, rgb(0xe23b3b));
            v.rect(c.x - 3.5, c.y - 1.5, 7.0, 3.0, rgb(0xe23b3b));
        }
    }
}
