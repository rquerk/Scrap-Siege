//! Robot roster and wave composition.

use macroquad::rand::gen_range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RobotKind {
    /// Melee walker, the backbone of every wave.
    Grunt,
    /// Small, fast spider bot that comes in packs.
    Skitter,
    /// Keeps its distance and fires plasma bolts.
    Gunner,
    /// Rolls up to you and self-destructs. Also explodes when destroyed.
    Bomber,
    /// Boss every fifth wave: slams, fires bolt fans and releases skitters.
    Juggernaut,
}

pub struct RobotSpec {
    pub radius: f32,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub attack_cd: f32,
    pub scrap: i64,
}

impl RobotKind {
    pub fn spec(self) -> RobotSpec {
        match self {
            RobotKind::Grunt => RobotSpec { radius: 12.0, hp: 55.0, speed: 68.0, damage: 14.0, attack_cd: 0.9, scrap: 10 },
            RobotKind::Skitter => RobotSpec { radius: 8.0, hp: 18.0, speed: 118.0, damage: 7.0, attack_cd: 0.6, scrap: 4 },
            RobotKind::Gunner => RobotSpec { radius: 12.0, hp: 70.0, speed: 58.0, damage: 12.0, attack_cd: 1.7, scrap: 20 },
            RobotKind::Bomber => RobotSpec { radius: 11.0, hp: 38.0, speed: 92.0, damage: 34.0, attack_cd: 0.6, scrap: 15 },
            RobotKind::Juggernaut => RobotSpec { radius: 26.0, hp: 1100.0, speed: 42.0, damage: 28.0, attack_cd: 1.4, scrap: 250 },
        }
    }
}

/// The robots of wave `n` (1-based) in spawn order.
pub fn build_wave(n: u32, players: usize, count_mult: f32) -> Vec<RobotKind> {
    let mut budget = (5.0 + n as f32 * 3.2) * (1.0 + 0.6 * (players.max(1) - 1) as f32) * count_mult;
    let boss = n.is_multiple_of(5);
    if boss {
        budget *= 0.5;
    }
    let mut out = Vec::new();
    while budget > 0.0 {
        let options: [(RobotKind, f32, f32, bool); 4] = [
            (RobotKind::Grunt, 3.0, 1.0, true),
            (RobotKind::Skitter, 2.0, 1.2, n >= 2),
            (RobotKind::Gunner, 1.4, 2.0, n >= 3),
            (RobotKind::Bomber, 1.2, 1.5, n >= 4),
        ];
        let total: f32 = options.iter().filter(|o| o.3).map(|o| o.1).sum();
        let mut roll = gen_range(0.0, total);
        let mut pick = options[0];
        for o in options.iter().filter(|o| o.3) {
            if roll < o.1 {
                pick = *o;
                break;
            }
            roll -= o.1;
        }
        // Skitters arrive in packs of three.
        let count = if pick.0 == RobotKind::Skitter { 3 } else { 1 };
        out.extend(std::iter::repeat_n(pick.0, count));
        budget -= pick.2;
    }
    if boss {
        out.insert(out.len().min(3), RobotKind::Juggernaut);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_grow_and_bosses_arrive_every_fifth_wave() {
        let w1 = build_wave(1, 1, 1.0);
        assert!(w1.iter().all(|k| *k == RobotKind::Grunt));
        assert!(!w1.is_empty());
        let w5 = build_wave(5, 2, 1.0);
        assert_eq!(w5.iter().filter(|k| **k == RobotKind::Juggernaut).count(), 1);
        let small: usize = (0..20).map(|_| build_wave(3, 1, 1.0).len()).sum();
        let big: usize = (0..20).map(|_| build_wave(9, 1, 1.0).len()).sum();
        assert!(big > small);
    }
}
