//! Weapon roster.

use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponKind {
    Rivet,
    Nailer,
    Scatter,
    Arc,
    Emp,
    Sentry,
    Lance,
}

pub struct WeaponSpec {
    pub name: &'static str,
    pub short: &'static str,
    /// Seconds between shots.
    pub cooldown: f32,
    /// Starting and maximum ammo; `None` means unlimited.
    pub ammo: Option<i32>,
    pub damage: f32,
    pub color: Color,
    pub blurb: &'static str,
}

impl WeaponKind {
    pub const ALL: [WeaponKind; 7] = [
        WeaponKind::Rivet,
        WeaponKind::Nailer,
        WeaponKind::Scatter,
        WeaponKind::Arc,
        WeaponKind::Emp,
        WeaponKind::Sentry,
        WeaponKind::Lance,
    ];

    pub fn spec(self) -> WeaponSpec {
        let c = Color::from_hex;
        match self {
            WeaponKind::Rivet => WeaponSpec {
                name: "Rivet Gun",
                short: "Rivet",
                cooldown: 0.26,
                ammo: None,
                damage: 18.0,
                color: c(0xf2c14e),
                blurb: "Never runs dry.",
            },
            WeaponKind::Nailer => WeaponSpec {
                name: "Nailer",
                short: "Nailer",
                cooldown: 0.085,
                ammo: Some(160),
                damage: 9.0,
                color: c(0xd8dde6),
                blurb: "Hold to spray nails.",
            },
            WeaponKind::Scatter => WeaponSpec {
                name: "Scrap Cannon",
                short: "Scatter",
                cooldown: 0.7,
                ammo: Some(32),
                damage: 12.0,
                color: c(0xe8833a),
                blurb: "Short-range burst of junk.",
            },
            WeaponKind::Arc => WeaponSpec {
                name: "Arc Caster",
                short: "Arc",
                cooldown: 0.42,
                ammo: Some(60),
                damage: 28.0,
                color: c(0x7fd8ff),
                blurb: "Lightning that jumps between robots.",
            },
            WeaponKind::Emp => WeaponSpec {
                name: "EMP Charge",
                short: "EMP",
                cooldown: 0.8,
                ammo: Some(10),
                damage: 55.0,
                color: c(0x5cf2e0),
                blurb: "Stuns robots. Harmless to humans.",
            },
            WeaponKind::Sentry => WeaponSpec {
                name: "Sentry Kit",
                short: "Sentry",
                cooldown: 1.0,
                ammo: Some(3),
                damage: 12.0,
                color: c(0x9be15d),
                blurb: "Deploys an auto-turret.",
            },
            WeaponKind::Lance => WeaponSpec {
                name: "Plasma Lance",
                short: "Lance",
                cooldown: 0.85,
                ammo: Some(20),
                damage: 75.0,
                color: c(0xc77dff),
                blurb: "Beam that pierces every robot in line.",
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub kind: WeaponKind,
    /// `None`: unlimited.
    pub ammo: Option<i32>,
    pub max: i32,
}

impl Slot {
    pub fn new(kind: WeaponKind, ammo_mult: f32) -> Slot {
        let base = kind.spec().ammo;
        let max = base.map_or(0, |a| (a as f32 * ammo_mult).round() as i32);
        Slot { kind, ammo: base.map(|_| max), max }
    }

    pub fn empty(&self) -> bool {
        self.ammo == Some(0)
    }

    pub fn refill(&mut self, fraction: f32) {
        if let Some(a) = &mut self.ammo {
            *a = (*a + (self.max as f32 * fraction).ceil() as i32).min(self.max);
        }
    }
}
