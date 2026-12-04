//! Upgrade cards offered to every player between waves.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::game::Player;
use crate::weapons::WeaponKind;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Card {
    Weapon(WeaponKind),
    Overclock,
    QuickHands,
    Plating,
    Servos,
    BigMags,
    DashCoil,
    FieldMedic,
    BuddySystem,
    SecondWind,
    SentryPlus,
    ArcPlus,
    Shrapnel,
    BigEmp,
    PatchKit,
}

impl Card {
    pub fn title(self) -> String {
        match self {
            Card::Weapon(k) => k.spec().name.to_string(),
            Card::Overclock => "Overclock".into(),
            Card::QuickHands => "Quick Hands".into(),
            Card::Plating => "Armor Plating".into(),
            Card::Servos => "Servo Boots".into(),
            Card::BigMags => "Big Magazines".into(),
            Card::DashCoil => "Dash Coil".into(),
            Card::FieldMedic => "Field Medic".into(),
            Card::BuddySystem => "Buddy System".into(),
            Card::SecondWind => "Second Wind".into(),
            Card::SentryPlus => "Sentry Mk II".into(),
            Card::ArcPlus => "Forked Lightning".into(),
            Card::Shrapnel => "Shrapnel".into(),
            Card::BigEmp => "Wide Pulse".into(),
            Card::PatchKit => "Patch Kit".into(),
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Card::Weapon(k) => k.spec().blurb,
            Card::Overclock => "+15% damage with every weapon.",
            Card::QuickHands => "Fire 12% faster.",
            Card::Plating => "+25 max health, fully healed.",
            Card::Servos => "Move 10% faster.",
            Card::BigMags => "+50% max ammo, refilled now.",
            Card::DashCoil => "Dash recharges 30% faster.",
            Card::FieldMedic => "Revive partners twice as fast. Slow regen.",
            Card::BuddySystem => "+15% damage near your partner.",
            Card::SecondWind => "Get back up once by yourself.",
            Card::SentryPlus => "+1 sentry, and they last longer.",
            Card::ArcPlus => "Arc jumps to 2 more robots.",
            Card::Shrapnel => "Scrap Cannon fires 3 more pellets.",
            Card::BigEmp => "EMP radius +40%.",
            Card::PatchKit => "Full health, full ammo.",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Card::Weapon(_) => "NEW WEAPON",
            Card::FieldMedic | Card::BuddySystem => "CO-OP",
            Card::PatchKit => "SUPPLY",
            Card::SentryPlus | Card::ArcPlus | Card::Shrapnel | Card::BigEmp => "MOD",
            _ => "PERK",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Card::Weapon(k) => k.spec().color,
            Card::FieldMedic | Card::BuddySystem => Color::from_hex(0x6fe3a1),
            Card::PatchKit => Color::from_hex(0xe0e0e0),
            Card::SentryPlus | Card::ArcPlus | Card::Shrapnel | Card::BigEmp => Color::from_hex(0xffb347),
            _ => Color::from_hex(0x8fb8ff),
        }
    }
}

fn pick_weighted(pool: &mut Vec<(Card, f32)>) -> Option<Card> {
    let total: f32 = pool.iter().map(|c| c.1).sum();
    if pool.is_empty() || total <= 0.0 {
        return None;
    }
    let mut roll = gen_range(0.0, total);
    let mut idx = pool.len() - 1;
    for (i, c) in pool.iter().enumerate() {
        if roll < c.1 {
            idx = i;
            break;
        }
        roll -= c.1;
    }
    Some(pool.remove(idx).0)
}

/// Three different cards for one player.
pub fn offer(p: &Player, coop: bool, wave: u32) -> Vec<Card> {
    let mut weapons: Vec<(Card, f32)> = WeaponKind::ALL[1..].iter().filter(|k| !p.has(**k)).map(|k| (Card::Weapon(*k), 1.0)).collect();
    let k = &p.perks;
    let mut perks: Vec<(Card, f32)> = vec![(Card::Overclock, 1.0), (Card::QuickHands, 1.0), (Card::Plating, 1.0), (Card::PatchKit, 0.7)];
    if k.speed < 1.35 {
        perks.push((Card::Servos, 0.8));
    }
    if p.weapons.iter().any(|w| w.ammo.is_some()) {
        perks.push((Card::BigMags, 0.9));
    }
    if k.dash_cd > 0.5 {
        perks.push((Card::DashCoil, 0.7));
    }
    if coop && k.revive < 3.0 {
        perks.push((Card::FieldMedic, 1.0));
    }
    if coop && !k.buddy {
        perks.push((Card::BuddySystem, 1.0));
    }
    if k.second_wind == 0 {
        perks.push((Card::SecondWind, 0.6));
    }
    for (kind, card) in [(WeaponKind::Sentry, Card::SentryPlus), (WeaponKind::Arc, Card::ArcPlus), (WeaponKind::Scatter, Card::Shrapnel), (WeaponKind::Emp, Card::BigEmp)] {
        if p.has(kind) {
            perks.push((card, 1.1));
        }
    }
    let mut out = Vec::new();
    // Early waves lean on new weapons so the arsenal grows quickly.
    let weapon_slots = if wave <= 2 { 2 } else if wave <= 6 { 1 } else { 0 };
    for _ in 0..weapon_slots {
        if let Some(c) = pick_weighted(&mut weapons) {
            out.push(c);
        }
    }
    let mut rest: Vec<(Card, f32)> = weapons.into_iter().map(|(c, w)| (c, w * 2.0)).chain(perks).collect();
    while out.len() < 3 {
        match pick_weighted(&mut rest) {
            Some(c) => out.push(c),
            None => break,
        }
    }
    out
}

pub fn apply(card: Card, p: &mut Player) {
    let k = &mut p.perks;
    match card {
        Card::Weapon(w) => {
            p.give_weapon(w);
        }
        Card::Overclock => k.damage *= 1.15,
        Card::QuickHands => k.cooldown *= 0.88,
        Card::Plating => {
            k.max_hp += 25.0;
            p.hp = k.max_hp;
        }
        Card::Servos => k.speed *= 1.1,
        Card::BigMags => {
            k.ammo *= 1.5;
            for w in &mut p.weapons {
                w.max = (w.max as f32 * 1.5).round() as i32;
                w.refill(1.0);
            }
        }
        Card::DashCoil => k.dash_cd *= 0.7,
        Card::FieldMedic => {
            k.revive *= 2.0;
            k.regen += 0.8;
        }
        Card::BuddySystem => k.buddy = true,
        Card::SecondWind => k.second_wind += 1,
        Card::SentryPlus => k.sentry_plus += 1,
        Card::ArcPlus => k.arc_chain += 2,
        Card::Shrapnel => k.pellets += 3,
        Card::BigEmp => k.emp_radius *= 1.4,
        Card::PatchKit => {
            p.hp = k.max_hp;
            for w in &mut p.weapons {
                w.refill(1.0);
            }
        }
    }
    p.cards.push(card);
}
