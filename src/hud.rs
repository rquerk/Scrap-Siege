//! Heads-up display and in-game overlays.

use macroquad::prelude::*;

use crate::arena::{PX_H, PX_W};
use crate::art::{LOOKS, team_color};
use crate::game::{PState, Phase, World};
use crate::view::{HUD_H, View, VW, alpha, rgb, rgba};
use crate::weapons::WeaponKind;

pub fn draw_hud(v: View, w: &World) {
    v.rect(0.0, 0.0, VW, HUD_H, rgb(0x15181d));
    v.rect(0.0, HUD_H - 2.0, VW, 2.0, rgb(0x2a2f38));
    for p in &w.players {
        let x0 = if p.idx == 0 { 12.0 } else { VW - 332.0 };
        draw_player_panel(v, w, p.idx, x0);
    }
    let cx = VW / 2.0;
    v.text_center(&format!("WAVE {}", w.wave), cx, 26.0, 28.0, rgb(0xffc857));
    let status = match w.phase {
        Phase::Countdown(t) => format!("starts in {}", t.ceil() as i32),
        Phase::Wave => format!("{} robots left", w.robots_left()),
        Phase::Cleared(_) => "cleared!".to_string(),
        Phase::Upgrades(_) => "upgrading".to_string(),
        Phase::GameOver(_) => "overrun".to_string(),
    };
    v.text_center(&status, cx, 42.0, 14.0, rgb(0xb8c0cc));
    v.text_center(&format!("SCRAP {}", w.scrap), cx, 54.0 - 2.0 + 0.0, 12.0, rgb(0xd9b44a));
}

fn draw_player_panel(v: View, w: &World, i: usize, x0: f32) {
    let p = &w.players[i];
    let team = team_color(i);
    let look = &LOOKS[p.look % LOOKS.len()];
    v.text_sh(&format!("P{} {}", i + 1, look.name.to_uppercase()), x0, 17.0, 16.0, team);
    // Health.
    let (bx, by, bw) = (x0, 23.0, 150.0);
    v.rect(bx, by, bw, 10.0, rgb(0x2a2f38));
    let f = (p.hp / p.perks.max_hp).clamp(0.0, 1.0);
    let hc = if f > 0.5 { rgb(0x6fe3a1) } else if f > 0.25 { rgb(0xffc857) } else { rgb(0xff5a4e) };
    v.rect(bx, by, bw * f, 10.0, hc);
    v.text(&format!("{}/{}", p.hp.ceil() as i32, p.perks.max_hp as i32), bx + 4.0, by + 9.0, 11.0, rgba(0x0e1013, 0.85));
    // Dash charge.
    let dash = 1.0 - (p.dash_cd / (1.4 * p.perks.dash_cd)).clamp(0.0, 1.0);
    v.rect(bx, by + 12.0, bw, 3.0, rgb(0x2a2f38));
    v.rect(bx, by + 12.0, bw * dash, 3.0, if dash >= 1.0 { rgb(0x8fb8ff) } else { rgb(0x4a5a80) });
    match p.state {
        PState::Down => {
            let pulse = 0.6 + 0.4 * (w.time * 6.0).sin();
            v.text_sh(&format!("DOWN  {:.0}s", p.bleed.max(0.0)), bx, by + 29.0, 14.0, alpha(rgb(0xff5a4e), pulse));
        }
        PState::Out => v.text_sh("OUT - back next wave", bx, by + 29.0, 13.0, rgb(0x9aa3ad)),
        PState::Up => {}
    }
    // Weapon readout.
    let slot = p.weapon();
    let spec = slot.kind.spec();
    let wx = x0 + 162.0;
    v.text_sh(spec.name, wx, 17.0, 15.0, spec.color);
    let ammo = slot.ammo.map_or("--".to_string(), |a| a.to_string());
    v.text_right(&ammo, x0 + 320.0, 17.0, 15.0, if slot.ammo == Some(0) { rgb(0xff5a4e) } else { WHITE });
    for (k, s) in p.weapons.iter().enumerate() {
        let x = wx + k as f32 * 22.0;
        let sel = k == p.current;
        v.rect(x, 24.0, 18.0, 18.0, if sel { rgba(0xffffff, 0.18) } else { rgb(0x20252d) });
        v.rect(x + 3.0, 30.0, 12.0, 6.0, alpha(s.kind.spec().color, if s.empty() { 0.3 } else { 1.0 }));
        if sel {
            v.rect_lines(x, 24.0, 18.0, 18.0, 1.5, team);
        }
        if w.players.len() == 1 {
            let num = WeaponKind::ALL.iter().position(|a| *a == s.kind).unwrap_or(0) + 1;
            v.text(&num.to_string(), x + 1.5, 52.0, 10.0, rgb(0x7a8290));
        }
    }
}

/// Boss bar and banners, drawn in arena coordinates.
pub fn draw_arena_overlay(v: View, w: &World) {
    if let Some(b) = w.boss() {
        let bw = 420.0;
        let x = (PX_W - bw) / 2.0;
        v.rect(x - 2.0, 10.0, bw + 4.0, 14.0, rgba(0x000000, 0.6));
        v.rect(x, 12.0, bw * (b.hp / b.max_hp).max(0.0), 10.0, rgb(0xff3b30));
        v.text_center("JUGGERNAUT", PX_W / 2.0, 38.0, 14.0, rgb(0xffb0a8));
    }
    if let Some(b) = &w.banner {
        let a = (b.t / 0.25).min(1.0) * ((2.6 - b.t) / 0.5).clamp(0.0, 1.0);
        let y = PX_H * 0.36;
        v.rect(0.0, y - 46.0, PX_W, 76.0, rgba(0x000000, 0.35 * a));
        v.text_center(&b.title, PX_W / 2.0, y, 46.0, alpha(b.color, a));
        v.text_center(&b.sub, PX_W / 2.0, y + 24.0, 18.0, rgba(0xe6e9ef, a));
    }
}

pub fn draw_upgrades(v: View, w: &World) {
    let Phase::Upgrades(t) = w.phase else { return };
    let a = (t / 0.3).min(1.0);
    v.rect(0.0, 0.0, PX_W, PX_H, rgba(0x05070a, 0.72 * a));
    v.text_center("WORKBENCH", PX_W / 2.0, 52.0, 34.0, alpha(rgb(0xffc857), a));
    v.text_center("Each survivor picks one upgrade", PX_W / 2.0, 74.0, 16.0, rgba(0xb8c0cc, a));
    let solo = w.picks.len() == 1;
    for (i, pk) in w.picks.iter().enumerate() {
        let team = team_color(i);
        let pw = 380.0;
        let x = if solo { (PX_W - pw) / 2.0 } else if i == 0 { 70.0 } else { PX_W - 70.0 - pw };
        let look = &LOOKS[w.players[i].look % LOOKS.len()];
        v.text_sh(&format!("P{}  {}", i + 1, look.name.to_uppercase()), x, 112.0, 20.0, alpha(team, a));
        for (k, card) in pk.options.iter().enumerate() {
            let y = 124.0 + k as f32 * 100.0;
            let sel = k == pk.cursor;
            let dim = if pk.done && !sel { 0.35 } else { 1.0 };
            let bg = if sel { rgb(0x262c36) } else { rgb(0x1a1e25) };
            v.rrect(x, y, pw, 88.0, 6.0, alpha(bg, a * dim));
            v.rect(x, y + 6.0, 5.0, 76.0, alpha(card.color(), a * dim));
            if sel {
                v.rect_lines(x, y, pw, 88.0, 2.5, alpha(team, a));
            }
            v.text(card.tag(), x + 18.0, y + 22.0, 13.0, alpha(card.color(), a * dim));
            v.text_sh(&card.title(), x + 18.0, y + 48.0, 24.0, alpha(WHITE, a * dim));
            v.text(card.desc(), x + 18.0, y + 72.0, 15.0, alpha(rgb(0xb8c0cc), a * dim));
        }
        if pk.done {
            v.text_center("READY", x + pw / 2.0, 440.0, 26.0, alpha(rgb(0x6fe3a1), a));
        }
    }
    let hint = if solo {
        "Up/Down to choose, fire to take it"
    } else {
        "P1: W/S + Space      P2: Up/Down + M      Gamepad: stick + A"
    };
    v.text_center(hint, PX_W / 2.0, PX_H - 30.0, 15.0, rgba(0x9aa3ad, a));
}

pub fn draw_pause(v: View) {
    v.rect(0.0, 0.0, PX_W, PX_H, rgba(0x05070a, 0.7));
    v.text_center("PAUSED", PX_W / 2.0, PX_H / 2.0 - 10.0, 48.0, WHITE);
    v.text_center("P / Enter / Start: resume      Esc: quit to menu", PX_W / 2.0, PX_H / 2.0 + 24.0, 18.0, rgb(0xb8c0cc));
}
