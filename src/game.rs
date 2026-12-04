//! Game simulation: players, robots, shots, waves and upgrades.
//!
//! Runs at a fixed 60 Hz with no rendering or audio calls. The front-end reads
//! the public state, drains `sounds`, and draws `fx`.

use std::collections::VecDeque;

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::arena::Arena;
use crate::audio::Sfx;
use crate::cards::{self, Card};
use crate::fx::{DecalKind, Fx};
use crate::input::PlayerInput;
use crate::nav::Flow;
use crate::robots::{RobotKind, build_wave};
use crate::weapons::{Slot, WeaponKind};

pub const DT: f32 = 1.0 / 60.0;
pub const PLAYER_R: f32 = 11.0;
const PLAYER_SPEED: f32 = 150.0;
const DASH_SPEED: f32 = 470.0;
const DASH_TIME: f32 = 0.17;
const DASH_CD: f32 = 1.4;
const BLEED_TIME: f32 = 20.0;
const REVIVE_TIME: f32 = 2.4;
const REVIVE_RANGE: f32 = 46.0;
const MAX_ALIVE: usize = 45;
const DRUM_HP: f32 = 25.0;
const DRUM_R: f32 = 11.0;
const SENTRY_R: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }

    fn hp(self) -> f32 {
        [0.75, 1.0, 1.3][self as usize]
    }

    fn damage(self) -> f32 {
        [0.6, 1.0, 1.35][self as usize]
    }

    fn count(self) -> f32 {
        [0.8, 1.0, 1.25][self as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub players: usize,
    pub arena: usize,
    pub difficulty: Difficulty,
    pub friendly_fire: bool,
    /// Keyboard players keep facing their aim while the fire key is held.
    pub aim_lock: bool,
    pub looks: [usize; 2],
}

impl Default for Config {
    fn default() -> Config {
        Config { players: 2, arena: 0, difficulty: Difficulty::Normal, friendly_fire: false, aim_lock: true, looks: [0, 1] }
    }
}

#[derive(Clone, Debug)]
pub struct Perks {
    pub max_hp: f32,
    pub damage: f32,
    pub cooldown: f32,
    pub speed: f32,
    pub ammo: f32,
    pub dash_cd: f32,
    pub revive: f32,
    pub regen: f32,
    pub buddy: bool,
    pub second_wind: u32,
    pub sentry_plus: u32,
    pub arc_chain: u32,
    pub pellets: u32,
    pub emp_radius: f32,
}

impl Default for Perks {
    fn default() -> Perks {
        Perks {
            max_hp: 100.0,
            damage: 1.0,
            cooldown: 1.0,
            speed: 1.0,
            ammo: 1.0,
            dash_cd: 1.0,
            revive: 1.0,
            regen: 0.0,
            buddy: false,
            second_wind: 0,
            sentry_plus: 0,
            arc_chain: 0,
            pellets: 0,
            emp_radius: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PState {
    Up,
    /// Downed: a partner can revive until the bleed-out timer ends.
    Down,
    /// Out until the next wave starts.
    Out,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub idx: usize,
    pub look: usize,
    pub pos: Vec2,
    pub aim: Vec2,
    pub vel: Vec2,
    pub hp: f32,
    pub state: PState,
    pub bleed: f32,
    pub revive: f32,
    pub invuln: f32,
    pub hurt: f32,
    pub weapons: Vec<Slot>,
    pub current: usize,
    pub cooldown: f32,
    pub dash_cd: f32,
    pub dash_t: f32,
    dash_dir: Vec2,
    pub walk: f32,
    pub recoil: f32,
    pub switch_flash: f32,
    pub perks: Perks,
    pub cards: Vec<Card>,
    pub kills: u32,
    pub downs: u32,
    pub revives: u32,
}

impl Player {
    fn new(idx: usize, look: usize, pos: Vec2) -> Player {
        Player {
            idx,
            look,
            pos,
            aim: vec2(if idx == 0 { 1.0 } else { -1.0 }, 0.0),
            vel: Vec2::ZERO,
            hp: 100.0,
            state: PState::Up,
            bleed: 0.0,
            revive: 0.0,
            invuln: 1.0,
            hurt: 0.0,
            weapons: vec![Slot::new(WeaponKind::Rivet, 1.0)],
            current: 0,
            cooldown: 0.0,
            dash_cd: 0.0,
            dash_t: 0.0,
            dash_dir: Vec2::X,
            walk: 0.0,
            recoil: 0.0,
            switch_flash: 0.0,
            perks: Perks::default(),
            cards: Vec::new(),
            kills: 0,
            downs: 0,
            revives: 0,
        }
    }

    /// A standalone figure for menus.
    pub fn preview(idx: usize, look: usize) -> Player {
        let mut p = Player::new(idx, look, Vec2::ZERO);
        p.invuln = 0.0;
        p
    }

    pub fn has(&self, k: WeaponKind) -> bool {
        self.weapons.iter().any(|w| w.kind == k)
    }

    pub fn give_weapon(&mut self, k: WeaponKind) {
        if let Some(i) = self.weapons.iter().position(|w| w.kind == k) {
            self.weapons[i].refill(1.0);
            self.current = i;
        } else {
            self.weapons.push(Slot::new(k, self.perks.ammo));
            // Keep roster order so number keys and HUD stay stable.
            self.weapons.sort_by_key(|w| WeaponKind::ALL.iter().position(|a| *a == w.kind));
            self.current = self.weapons.iter().position(|w| w.kind == k).unwrap_or(0);
        }
        self.switch_flash = 1.0;
    }

    pub fn weapon(&self) -> &Slot {
        &self.weapons[self.current.min(self.weapons.len() - 1)]
    }

    pub fn dashing(&self) -> bool {
        self.dash_t > 0.0
    }
}

#[derive(Clone, Debug)]
pub struct Robot {
    pub kind: RobotKind,
    pub pos: Vec2,
    pub vel: Vec2,
    knock: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub radius: f32,
    speed: f32,
    damage: f32,
    cd: f32,
    pub stun: f32,
    pub flash: f32,
    pub facing: Vec2,
    pub anim: f32,
    pub attack_anim: f32,
    /// Bomber: seconds until detonation once armed.
    pub fuse: Option<f32>,
    summon: f32,
    volley: f32,
    strafe: f32,
    pub age: f32,
    pub dead: bool,
    killer: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    Rivet,
    Nail,
    Pellet,
    Emp,
    SentryRound,
    Bolt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Player(usize),
    Robot,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub kind: ShotKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub dmg: f32,
    pub life: f32,
    pub owner: Owner,
    pub radius: f32,
    pub dead: bool,
}

#[derive(Clone, Debug)]
pub struct Sentry {
    pub owner: usize,
    pub pos: Vec2,
    pub aim: Vec2,
    pub hp: f32,
    pub life: f32,
    pub max_life: f32,
    cd: f32,
    pub recoil: f32,
    pub dead: bool,
}

#[derive(Clone, Debug)]
pub struct Drum {
    pub pos: Vec2,
    pub hp: f32,
    pub alive: bool,
    pub flash: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    Scrap(i64),
    Ammo,
    Health,
}

#[derive(Clone, Debug)]
pub struct Pickup {
    pub kind: PickupKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    taken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BoomKind {
    Fire,
    Emp,
}

#[derive(Clone, Copy, Debug)]
struct Boom {
    pos: Vec2,
    radius: f32,
    dmg_robots: f32,
    dmg_players: f32,
    owner: Option<usize>,
    kind: BoomKind,
}

#[derive(Clone, Debug)]
pub struct Picks {
    pub options: Vec<Card>,
    pub cursor: usize,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Countdown(f32),
    Wave,
    Cleared(f32),
    Upgrades(f32),
    GameOver(f32),
}

#[derive(Clone, Debug)]
pub struct Banner {
    pub title: String,
    pub sub: String,
    pub t: f32,
    pub color: Color,
}

pub struct World {
    pub cfg: Config,
    pub arena: Arena,
    flow: Flow,
    pub players: Vec<Player>,
    pub robots: Vec<Robot>,
    pub shots: Vec<Shot>,
    pub sentries: Vec<Sentry>,
    pub drums: Vec<Drum>,
    pub pickups: Vec<Pickup>,
    booms: Vec<Boom>,
    pub fx: Fx,
    pub wave: u32,
    queue: VecDeque<RobotKind>,
    spawn_timer: f32,
    pub phase: Phase,
    pub picks: Vec<Picks>,
    pub scrap: i64,
    pub kills: u32,
    pub time: f32,
    pub tick: u64,
    pub shake: f32,
    pub banner: Option<Banner>,
    pub sounds: Vec<Sfx>,
    /// Hatch glow (0–1) per hatch, raised when a robot comes through.
    pub hatch_glow: Vec<f32>,
}

fn rot(v: Vec2, a: f32) -> Vec2 {
    Vec2::from_angle(a).rotate(v)
}

/// Distance from `p` to the segment `a → b`.
fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

impl World {
    pub fn new(cfg: Config) -> World {
        let arena = Arena::load(cfg.arena);
        let n = cfg.players.clamp(1, 2);
        let players = (0..n).map(|i| Player::new(i, cfg.looks[i], arena.player_spawns[i])).collect();
        let drums = arena.drums.iter().map(|&pos| Drum { pos, hp: DRUM_HP, alive: true, flash: 0.0 }).collect();
        let hatch_glow = vec![0.0; arena.hatches.len()];
        let mut w = World {
            cfg,
            arena,
            flow: Flow::new(),
            players,
            robots: Vec::new(),
            shots: Vec::new(),
            sentries: Vec::new(),
            drums,
            pickups: Vec::new(),
            booms: Vec::new(),
            fx: Fx::default(),
            wave: 0,
            queue: VecDeque::new(),
            spawn_timer: 0.0,
            phase: Phase::Countdown(0.0),
            picks: Vec::new(),
            scrap: 0,
            kills: 0,
            time: 0.0,
            tick: 0,
            shake: 0.0,
            banner: None,
            sounds: Vec::new(),
            hatch_glow,
        };
        w.refresh_flow();
        w.begin_countdown();
        w
    }

    pub fn coop(&self) -> bool {
        self.players.len() > 1
    }

    pub fn robots_left(&self) -> usize {
        self.queue.len() + self.robots.len()
    }

    pub fn boss(&self) -> Option<&Robot> {
        self.robots.iter().find(|r| r.kind == RobotKind::Juggernaut)
    }

    fn sound(&mut self, s: Sfx) {
        self.sounds.push(s);
    }

    fn banner(&mut self, title: impl Into<String>, sub: impl Into<String>, color: Color) {
        self.banner = Some(Banner { title: title.into(), sub: sub.into(), t: 0.0, color });
    }

    fn refresh_flow(&mut self) {
        let seeds: Vec<Vec2> = self.players.iter().filter(|p| p.state == PState::Up).map(|p| p.pos).collect();
        self.flow.compute(&self.arena, &seeds);
    }

    // ----- main loop ------------------------------------------------------

    pub fn step(&mut self, inp: &[PlayerInput; 2]) {
        self.time += DT;
        self.tick += 1;
        self.shake = (self.shake - DT * 40.0).max(0.0);
        if let Some(b) = &mut self.banner {
            b.t += DT;
            if b.t > 2.6 {
                self.banner = None;
            }
        }
        for g in &mut self.hatch_glow {
            *g = (*g - DT * 1.5).max(0.0);
        }
        match self.phase {
            Phase::Upgrades(t) => {
                self.phase = Phase::Upgrades(t + DT);
                self.step_upgrades(inp, t);
                self.fx.update(DT);
                return;
            }
            Phase::GameOver(t) => {
                self.phase = Phase::GameOver(t + DT);
                self.step_robots();
                self.step_shots();
                self.settle();
                self.fx.update(DT);
                return;
            }
            _ => {}
        }
        for i in 0..self.players.len() {
            self.step_player(i, &inp[i]);
        }
        self.step_revives();
        self.step_sentries();
        self.step_robots();
        self.step_shots();
        self.settle();
        self.separate();
        self.step_pickups();
        for d in &mut self.drums {
            d.flash = (d.flash - DT * 4.0).max(0.0);
        }
        if self.tick.is_multiple_of(6) {
            self.refresh_flow();
        }
        self.step_phase();
        self.fx.update(DT);
    }

    // ----- waves ----------------------------------------------------------

    fn begin_countdown(&mut self) {
        self.wave += 1;
        // Everyone comes back for the new wave.
        let anchor = self.players.iter().find(|p| p.state == PState::Up).map(|p| p.pos);
        for i in 0..self.players.len() {
            let spawn = self.arena.player_spawns[i];
            let p = &mut self.players[i];
            if p.state != PState::Up {
                p.state = PState::Up;
                p.hp = p.perks.max_hp * 0.5;
                p.pos = anchor.map_or(spawn, |a| a + vec2(if i == 0 { -18.0 } else { 18.0 }, 0.0));
                self.arena.collide_circle(&mut p.pos, PLAYER_R);
            }
            p.invuln = 1.5;
        }
        for d in &mut self.drums {
            if !d.alive {
                *d = Drum { pos: d.pos, hp: DRUM_HP, alive: true, flash: 1.0 };
            }
        }
        self.queue = build_wave(self.wave, self.players.len(), self.cfg.difficulty.count()).into();
        self.spawn_timer = 0.6;
        self.phase = Phase::Countdown(3.0);
        let sub = if self.wave.is_multiple_of(5) { "A Juggernaut is coming!".to_string() } else { format!("{} robots inbound", self.queue.len()) };
        self.banner(format!("WAVE {}", self.wave), sub, Color::from_hex(0xffc857));
    }

    fn step_phase(&mut self) {
        if !matches!(self.phase, Phase::GameOver(_)) && self.players.iter().all(|p| p.state != PState::Up) {
            self.phase = Phase::GameOver(0.0);
            self.sound(Sfx::GameOver);
            self.banner("OVERRUN", format!("You held out until wave {}", self.wave), Color::from_hex(0xff5a4e));
            return;
        }
        match self.phase {
            Phase::Countdown(t) => {
                let t = t - DT;
                self.phase = if t <= 0.0 {
                    self.sound(Sfx::WaveStart);
                    Phase::Wave
                } else {
                    Phase::Countdown(t)
                };
            }
            Phase::Wave => {
                self.spawn_timer -= DT;
                let alive = self.robots.iter().filter(|r| !r.dead).count();
                if self.spawn_timer <= 0.0 && alive < MAX_ALIVE && !self.queue.is_empty() {
                    let kind = self.queue[0];
                    if self.spawn_robot(kind, None) {
                        self.queue.pop_front();
                        let pack = kind == RobotKind::Skitter && self.queue.front() == Some(&RobotKind::Skitter);
                        let base = (1.3 - 0.05 * self.wave as f32).max(0.35) / (1.0 + 0.35 * (self.players.len() - 1) as f32);
                        self.spawn_timer = if pack { 0.15 } else { base * gen_range(0.7, 1.3) };
                    } else {
                        self.spawn_timer = 0.2;
                    }
                }
                if self.queue.is_empty() && self.robots.is_empty() {
                    self.phase = Phase::Cleared(2.6);
                    self.sound(Sfx::WaveClear);
                    self.banner(format!("WAVE {} CLEARED", self.wave), "Collect the scrap!", Color::from_hex(0x6fe3a1));
                }
            }
            Phase::Cleared(t) => {
                let t = t - DT;
                if t <= 0.0 {
                    self.begin_upgrades();
                } else {
                    self.phase = Phase::Cleared(t);
                }
            }
            _ => {}
        }
    }

    fn begin_upgrades(&mut self) {
        // Leftover pickups go straight to the team.
        for pk in std::mem::take(&mut self.pickups) {
            if let PickupKind::Scrap(v) = pk.kind {
                self.scrap += v;
            }
        }
        let coop = self.coop();
        self.picks = self.players.iter().map(|p| Picks { options: cards::offer(p, coop, self.wave), cursor: 0, done: false }).collect();
        self.phase = Phase::Upgrades(0.0);
        self.sound(Sfx::Card);
    }

    fn step_upgrades(&mut self, inp: &[PlayerInput; 2], t: f32) {
        // A short grace period so a held fire button does not pick by accident.
        if t < 0.5 {
            return;
        }
        for i in 0..self.picks.len() {
            let pk = &mut self.picks[i];
            if pk.done || pk.options.is_empty() {
                pk.done = true;
                continue;
            }
            let n = pk.options.len();
            if inp[i].up {
                pk.cursor = (pk.cursor + n - 1) % n;
                self.sounds.push(Sfx::Click);
            }
            if inp[i].down {
                pk.cursor = (pk.cursor + 1) % n;
                self.sounds.push(Sfx::Click);
            }
            if inp[i].confirm {
                let card = pk.options[pk.cursor];
                pk.done = true;
                cards::apply(card, &mut self.players[i]);
                self.sounds.push(Sfx::Confirm);
            }
        }
        if self.picks.iter().all(|p| p.done) {
            self.picks.clear();
            self.begin_countdown();
        }
    }

    /// Bring a robot in through a hatch (or at `at`).
    fn spawn_robot(&mut self, kind: RobotKind, at: Option<Vec2>) -> bool {
        let pos = match at {
            Some(p) => p,
            None => {
                let n = self.arena.hatches.len();
                if n == 0 {
                    return false;
                }
                let start = gen_range(0, n);
                let free = (0..n).map(|k| (start + k) % n).find(|&h| {
                    let hp = self.arena.hatches[h];
                    self.robots.iter().all(|r| r.pos.distance(hp) > r.radius + 14.0)
                        && self.players.iter().all(|p| p.pos.distance(hp) > 40.0)
                });
                let Some(h) = free else { return false };
                self.hatch_glow[h] = 1.0;
                self.arena.hatches[h]
            }
        };
        let s = kind.spec();
        let d = self.cfg.difficulty;
        let mut hp = s.hp * d.hp() * (1.0 + 0.07 * (self.wave.saturating_sub(1)) as f32);
        if kind == RobotKind::Juggernaut {
            hp *= 1.0 + 0.6 * (self.players.len() - 1) as f32;
            self.sound(Sfx::BossRoar);
            self.banner("JUGGERNAUT", "Focus fire!", Color::from_hex(0xff5a4e));
            self.shake = self.shake.max(10.0);
        }
        self.robots.push(Robot {
            kind,
            pos,
            vel: Vec2::ZERO,
            knock: Vec2::ZERO,
            hp,
            max_hp: hp,
            radius: s.radius,
            speed: s.speed * gen_range(0.9, 1.1) * (1.0 + 0.01 * self.wave.min(20) as f32),
            damage: s.damage * d.damage(),
            cd: 0.5,
            stun: 0.0,
            flash: 0.0,
            facing: Vec2::Y,
            anim: gen_range(0.0, 10.0),
            attack_anim: 0.0,
            fuse: None,
            summon: 6.0,
            volley: 2.5,
            strafe: if gen_range(0, 2) == 0 { -1.0 } else { 1.0 },
            age: 0.0,
            dead: false,
            killer: None,
        });
        true
    }

    // ----- players --------------------------------------------------------

    fn step_player(&mut self, i: usize, inp: &PlayerInput) {
        let aim_lock = self.cfg.aim_lock;
        let p = &mut self.players[i];
        p.cooldown -= DT;
        p.dash_cd -= DT;
        p.dash_t -= DT;
        p.invuln -= DT;
        p.hurt = (p.hurt - DT * 4.0).max(0.0);
        p.recoil = (p.recoil - DT * 8.0).max(0.0);
        p.switch_flash = (p.switch_flash - DT * 2.0).max(0.0);
        if p.state != PState::Up {
            p.vel = Vec2::ZERO;
            return;
        }
        if p.perks.regen > 0.0 {
            p.hp = (p.hp + p.perks.regen * DT).min(p.perks.max_hp);
        }
        let n = p.weapons.len();
        if inp.next && n > 1 {
            p.current = (p.current + 1) % n;
            p.switch_flash = 1.0;
        }
        if inp.prev && n > 1 {
            p.current = (p.current + n - 1) % n;
            p.switch_flash = 1.0;
        }
        if let Some(k) = inp.select.and_then(|s| WeaponKind::ALL.get(s))
            && let Some(idx) = p.weapons.iter().position(|w| w.kind == *k)
        {
            p.current = idx;
            p.switch_flash = 1.0;
        }
        if let Some(a) = inp.aim {
            p.aim = a;
        } else if inp.mv.length() > 0.2 && !(aim_lock && inp.fire) {
            p.aim = inp.mv.normalize();
        }
        let mut dashed = false;
        if inp.dash && p.dash_cd <= 0.0 {
            p.dash_dir = if inp.mv.length() > 0.2 { inp.mv.normalize() } else { p.aim };
            p.dash_t = DASH_TIME;
            p.dash_cd = DASH_CD * p.perks.dash_cd;
            dashed = true;
        }
        let vel = if p.dash_t > 0.0 { p.dash_dir * DASH_SPEED } else { inp.mv * PLAYER_SPEED * p.perks.speed };
        p.pos += vel * DT;
        self.arena.collide_circle(&mut p.pos, PLAYER_R);
        p.vel = vel;
        if vel.length() > 1.0 {
            p.walk += DT * vel.length() / 16.0;
        }
        let (pos, dashing) = (p.pos, p.dash_t > 0.0);
        if dashed {
            self.sound(Sfx::Dash);
        }
        if dashing {
            let c = if i == 0 { Color::from_hex(0xff9f43) } else { Color::from_hex(0x3ad6e0) };
            self.fx.glow(pos + vec2(gen_range(-5.0, 5.0), gen_range(-14.0, 0.0)), -vel * 0.1, 5.0, 0.25, Color { a: 0.5, ..c });
        }
        if inp.fire {
            self.try_fire(i);
        }
    }

    fn buddy_mult(&self, i: usize) -> f32 {
        let p = &self.players[i];
        let near = self.players.iter().any(|o| o.idx != i && o.state == PState::Up && o.pos.distance(p.pos) < 160.0);
        if p.perks.buddy && near { 1.15 } else { 1.0 }
    }

    fn try_fire(&mut self, i: usize) {
        let buddy = self.buddy_mult(i);
        let p = &mut self.players[i];
        if p.cooldown > 0.0 {
            return;
        }
        if p.weapon().empty() {
            // Out of ammo: fall back to the rivet gun.
            p.current = 0;
            p.cooldown = 0.25;
            p.switch_flash = 1.0;
            let pos = p.pos;
            self.sound(Sfx::Empty);
            self.fx.text(pos - vec2(0.0, 40.0), "EMPTY", Color::from_hex(0xff8080), 14.0);
            return;
        }
        let kind = p.weapon().kind;
        let spec = kind.spec();
        let perks = p.perks.clone();
        let (pos, aim) = (p.pos, p.aim);
        let dmg = spec.damage * perks.damage * buddy;
        let muzzle = pos + aim * 18.0;
        let fired = match kind {
            WeaponKind::Rivet => {
                self.add_shot(ShotKind::Rivet, muzzle, rot(aim, gen_range(-0.03, 0.03)) * 640.0, dmg, 1.2, Owner::Player(i), 3.0);
                self.sound(Sfx::Rivet);
                true
            }
            WeaponKind::Nailer => {
                self.add_shot(ShotKind::Nail, muzzle, rot(aim, gen_range(-0.09, 0.09)) * 720.0, dmg, 0.9, Owner::Player(i), 2.5);
                self.sound(Sfx::Nail);
                true
            }
            WeaponKind::Scatter => {
                let n = 7 + perks.pellets;
                for k in 0..n {
                    let a = -0.3 + 0.6 * k as f32 / (n - 1) as f32 + gen_range(-0.05, 0.05);
                    self.add_shot(ShotKind::Pellet, muzzle, rot(aim, a) * gen_range(470.0, 600.0), dmg, gen_range(0.28, 0.36), Owner::Player(i), 3.0);
                }
                self.sound(Sfx::Scatter);
                self.shake = self.shake.max(3.0);
                true
            }
            WeaponKind::Arc => self.fire_arc(i, muzzle, aim, dmg, 3 + perks.arc_chain),
            WeaponKind::Emp => {
                self.add_shot(ShotKind::Emp, muzzle, aim * 360.0, dmg, 0.8, Owner::Player(i), 5.0);
                self.sound(Sfx::EmpThrow);
                true
            }
            WeaponKind::Sentry => {
                self.deploy_sentry(i, pos + aim * 26.0, perks.sentry_plus);
                true
            }
            WeaponKind::Lance => {
                self.fire_lance(i, muzzle, aim, dmg);
                true
            }
        };
        let p = &mut self.players[i];
        if fired {
            p.cooldown = spec.cooldown * perks.cooldown;
            p.recoil = 1.0;
            let slot = &mut p.weapons[p.current];
            if let Some(a) = &mut slot.ammo {
                *a -= 1;
            }
            if !matches!(kind, WeaponKind::Sentry | WeaponKind::Emp) {
                self.fx.flash(muzzle, aim, if kind == WeaponKind::Scatter { 14.0 } else { 9.0 }, spec.color);
            }
        } else {
            p.cooldown = 0.12;
        }
    }

    fn add_shot(&mut self, kind: ShotKind, pos: Vec2, vel: Vec2, dmg: f32, life: f32, owner: Owner, radius: f32) {
        self.shots.push(Shot { kind, pos, vel, dmg, life, owner, radius, dead: false });
    }

    fn fire_arc(&mut self, i: usize, muzzle: Vec2, aim: Vec2, dmg: f32, chain: u32) -> bool {
        let from = self.players[i].pos;
        let first = self
            .robots
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.dead)
            .filter(|(_, r)| {
                let d = r.pos - from;
                d.length() < 250.0 && d.normalize_or_zero().dot(aim) > 0.6 && self.arena.clear_line(muzzle, r.pos, true)
            })
            .min_by(|a, b| a.1.pos.distance(from).total_cmp(&b.1.pos.distance(from)))
            .map(|(k, _)| k);
        let Some(first) = first else {
            // Fizzle: a short spark, no ammo used.
            let end = muzzle + rot(aim, gen_range(-0.4, 0.4)) * 40.0;
            self.fx.lightning(&[muzzle, end]);
            self.sound(Sfx::Fizzle);
            return false;
        };
        let mut hit = vec![first];
        let mut last = self.robots[first].pos;
        for _ in 0..chain {
            let next = self
                .robots
                .iter()
                .enumerate()
                .filter(|(k, r)| !r.dead && !hit.contains(k) && r.pos.distance(last) < 140.0 && self.arena.clear_line(last, r.pos, true))
                .min_by(|a, b| a.1.pos.distance(last).total_cmp(&b.1.pos.distance(last)))
                .map(|(k, _)| k);
            match next {
                Some(k) => {
                    hit.push(k);
                    last = self.robots[k].pos;
                }
                None => break,
            }
        }
        let mut pts = vec![muzzle];
        for &k in &hit {
            let r = &self.robots[k];
            pts.push(r.pos - vec2(0.0, 12.0));
            let dir = (r.pos - from).normalize_or_zero();
            self.damage_robot(k, dmg, Some(i), dir * 60.0);
            let r = &mut self.robots[k];
            r.stun = r.stun.max(if r.kind == RobotKind::Juggernaut { 0.05 } else { 0.3 });
        }
        self.fx.lightning(&pts);
        for p in &pts[1..] {
            self.fx.sparks(*p, Vec2::ZERO, 4, Color::from_hex(0xbfefff));
        }
        self.sound(Sfx::Arc);
        true
    }

    fn fire_lance(&mut self, i: usize, muzzle: Vec2, aim: Vec2, dmg: f32) {
        let len = self.arena.ray(muzzle, aim, 700.0);
        let end = muzzle + aim * len;
        for k in 0..self.robots.len() {
            let r = &self.robots[k];
            if !r.dead && seg_dist(r.pos, muzzle, end) < r.radius + 6.0 {
                self.damage_robot(k, dmg, Some(i), aim * 140.0);
            }
        }
        for k in 0..self.drums.len() {
            if self.drums[k].alive && seg_dist(self.drums[k].pos, muzzle, end) < DRUM_R + 4.0 {
                self.hit_drum(k, dmg, Some(i));
            }
        }
        if self.cfg.friendly_fire {
            for o in 0..self.players.len() {
                if o != i && seg_dist(self.players[o].pos, muzzle, end) < PLAYER_R + 2.0 {
                    self.hurt_player(o, dmg * 0.35);
                }
            }
        }
        self.fx.beam(muzzle - vec2(0.0, 12.0), end - vec2(0.0, 12.0), WeaponKind::Lance.spec().color);
        self.fx.sparks(end, -aim, 8, Color::from_hex(0xe0b0ff));
        self.sound(Sfx::Lance);
        self.shake = self.shake.max(4.0);
    }

    fn deploy_sentry(&mut self, owner: usize, at: Vec2, plus: u32) {
        let mut pos = at;
        if self.arena.solid_at(pos) {
            pos = self.players[owner].pos;
        }
        self.arena.collide_circle(&mut pos, SENTRY_R);
        let max = 2 + plus as usize;
        let mine: Vec<usize> = self.sentries.iter().enumerate().filter(|(_, s)| s.owner == owner && !s.dead).map(|(k, _)| k).collect();
        if mine.len() >= max {
            self.sentries[mine[0]].dead = true;
        }
        let life = 25.0 + 10.0 * plus as f32;
        let aim = self.players[owner].aim;
        self.sentries.push(Sentry { owner, pos, aim, hp: 120.0, life, max_life: life, cd: 0.4, recoil: 0.0, dead: false });
        self.fx.ring(pos, 4.0, 26.0, 0.3, Color::from_hex(0x9be15d));
        self.sound(Sfx::SentryDeploy);
    }

    pub fn hurt_player(&mut self, i: usize, dmg: f32) {
        let p = &mut self.players[i];
        if p.state != PState::Up || p.invuln > 0.0 || p.dash_t > 0.0 {
            return;
        }
        p.hp -= dmg;
        p.hurt = 1.0;
        p.invuln = 0.45;
        let pos = p.pos;
        self.shake = self.shake.max(5.0);
        self.fx.sparks(pos - vec2(0.0, 14.0), Vec2::ZERO, 6, Color::from_hex(0xff6b6b));
        let p = &mut self.players[i];
        if p.hp > 0.0 {
            self.sounds.push(Sfx::PlayerHurt);
            return;
        }
        if p.perks.second_wind > 0 {
            p.perks.second_wind -= 1;
            p.hp = p.perks.max_hp * 0.5;
            p.invuln = 2.0;
            self.fx.ring(pos, 6.0, 60.0, 0.5, Color::from_hex(0x6fe3a1));
            self.fx.text(pos - vec2(0.0, 44.0), "SECOND WIND", Color::from_hex(0x6fe3a1), 16.0);
            self.sound(Sfx::Revive);
            return;
        }
        p.hp = 0.0;
        p.state = PState::Down;
        p.bleed = BLEED_TIME;
        p.revive = 0.0;
        p.downs += 1;
        let coop = self.coop();
        self.sound(Sfx::PlayerDown);
        if coop {
            self.fx.text(pos - vec2(0.0, 44.0), format!("P{} DOWN!", i + 1), Color::from_hex(0xff5a4e), 18.0);
        }
        self.refresh_flow();
    }

    fn step_revives(&mut self) {
        for d in 0..self.players.len() {
            if self.players[d].state != PState::Down {
                continue;
            }
            let dpos = self.players[d].pos;
            let reviver = (0..self.players.len()).find(|&u| u != d && self.players[u].state == PState::Up && self.players[u].pos.distance(dpos) < REVIVE_RANGE);
            let rate = reviver.map(|u| self.players[u].perks.revive);
            let p = &mut self.players[d];
            p.bleed -= DT;
            match rate {
                Some(r) => p.revive += DT * r,
                None => p.revive = (p.revive - DT * 0.5).max(0.0),
            }
            if p.revive >= REVIVE_TIME {
                p.state = PState::Up;
                p.hp = p.perks.max_hp * 0.4;
                p.invuln = 1.5;
                p.revive = 0.0;
                if let Some(u) = reviver {
                    self.players[u].revives += 1;
                }
                self.fx.ring(dpos, 6.0, 50.0, 0.4, Color::from_hex(0x6fe3a1));
                self.fx.text(dpos - vec2(0.0, 44.0), "REVIVED", Color::from_hex(0x6fe3a1), 16.0);
                self.sound(Sfx::Revive);
                self.refresh_flow();
            } else if p.bleed <= 0.0 {
                p.state = PState::Out;
                self.fx.text(dpos - vec2(0.0, 44.0), format!("P{} is out until next wave", d + 1), Color::from_hex(0xff8080), 14.0);
            }
        }
    }

    // ----- sentries -------------------------------------------------------

    fn step_sentries(&mut self) {
        let targets: Vec<Vec2> = self.robots.iter().filter(|r| !r.dead).map(|r| r.pos).collect();
        let mut fire = Vec::new();
        for s in &mut self.sentries {
            s.life -= DT;
            s.cd -= DT;
            s.recoil = (s.recoil - DT * 8.0).max(0.0);
            if s.life <= 0.0 || s.hp <= 0.0 {
                s.dead = true;
                continue;
            }
            let best = targets
                .iter()
                .filter(|t| t.distance(s.pos) < 300.0 && self.arena.clear_line(s.pos, **t, true))
                .min_by(|a, b| a.distance(s.pos).total_cmp(&b.distance(s.pos)));
            if let Some(t) = best {
                let want = (*t - s.pos).normalize_or_zero();
                s.aim = s.aim.lerp(want, 0.35).normalize_or_zero();
                if s.cd <= 0.0 && s.aim.dot(want) > 0.95 {
                    s.cd = 0.3;
                    s.recoil = 1.0;
                    fire.push((s.owner, s.pos + s.aim * 14.0, s.aim));
                }
            }
        }
        for (owner, pos, aim) in fire {
            let dmg = 12.0 * self.players[owner].perks.damage;
            self.add_shot(ShotKind::SentryRound, pos, aim * 620.0, dmg, 0.7, Owner::Player(owner), 2.5);
            self.fx.flash(pos, aim, 7.0, Color::from_hex(0xb8ff8a));
            self.sound(Sfx::SentryShot);
        }
        let mut gone = Vec::new();
        self.sentries.retain(|s| {
            if s.dead {
                gone.push(s.pos);
            }
            !s.dead
        });
        for pos in gone {
            self.fx.sparks(pos, Vec2::ZERO, 10, Color::from_hex(0xb8ff8a));
            self.fx.smoke(pos, 4, 14.0);
            self.fx.debris(pos, 4, Color::from_hex(0x5a6b3a));
        }
    }

    // ----- robots ---------------------------------------------------------

    fn step_robots(&mut self) {
        let players: Vec<(usize, Vec2)> = self.players.iter().filter(|p| p.state == PState::Up).map(|p| (p.idx, p.pos)).collect();
        let sentries: Vec<(usize, Vec2)> = self.sentries.iter().enumerate().filter(|(_, s)| !s.dead).map(|(k, s)| (k, s.pos)).collect();
        enum Act {
            HitPlayer(usize, f32, Vec2),
            HitSentry(usize, f32),
            Slam(Vec2, f32),
            Bolt(Vec2, Vec2, f32),
            Summon(Vec2),
        }
        let mut acts = Vec::new();
        let arena = &self.arena;
        let flow = &self.flow;
        let game_over = matches!(self.phase, Phase::GameOver(_));
        for r in &mut self.robots {
            if r.dead {
                continue;
            }
            r.cd -= DT;
            r.flash = (r.flash - DT).max(0.0);
            r.attack_anim = (r.attack_anim - DT * 4.0).max(0.0);
            r.age += DT;
            r.anim += DT;
            r.knock *= 0.82;
            if r.stun > 0.0 {
                r.stun -= DT;
                r.vel *= 0.8;
                r.pos += r.knock * DT;
                arena.collide_circle(&mut r.pos, r.radius);
                continue;
            }
            if let Some(f) = &mut r.fuse {
                *f -= DT;
                if *f <= 0.0 {
                    r.dead = true;
                }
                r.vel *= 0.7;
                continue;
            }
            let target = players.iter().min_by(|a, b| a.1.distance(r.pos).total_cmp(&b.1.distance(r.pos))).copied();
            let Some((_, tp)) = target.filter(|_| !game_over) else {
                // Nobody left: idle and turn in place.
                r.vel *= 0.9;
                r.pos += r.vel * DT;
                continue;
            };
            let to = tp - r.pos;
            let dist = to.length();
            let dir = to.normalize_or_zero();
            let path = || {
                if dist < 230.0 && arena.clear_line(r.pos, tp, false) {
                    dir
                } else {
                    flow.step_dir(arena, r.pos).unwrap_or(dir)
                }
            };
            let desired = match r.kind {
                RobotKind::Gunner => {
                    let los = arena.clear_line(r.pos, tp, true);
                    if (r.anim * 0.4).fract() < DT * 0.4 {
                        r.strafe = -r.strafe;
                    }
                    if los && dist < 160.0 {
                        (-dir + dir.perp() * r.strafe * 0.5).normalize_or_zero()
                    } else if los && dist < 290.0 {
                        dir.perp() * r.strafe * 0.6
                    } else {
                        path()
                    }
                }
                _ => path(),
            };
            r.vel = r.vel.lerp(desired * r.speed, 0.18);
            r.facing = r.facing.lerp(dir, 0.2).normalize_or(Vec2::Y);
            r.pos += (r.vel + r.knock) * DT;
            arena.collide_circle(&mut r.pos, r.radius);

            match r.kind {
                RobotKind::Grunt | RobotKind::Skitter | RobotKind::Juggernaut => {
                    let reach = if r.kind == RobotKind::Juggernaut { 22.0 } else { 6.0 };
                    if r.cd <= 0.0 {
                        let hit_p = players.iter().find(|(_, p)| p.distance(r.pos) < r.radius + PLAYER_R + reach);
                        let hit_s = sentries.iter().find(|(_, s)| s.distance(r.pos) < r.radius + SENTRY_R + reach);
                        if r.kind == RobotKind::Juggernaut && (hit_p.is_some() || hit_s.is_some()) {
                            acts.push(Act::Slam(r.pos, r.damage));
                            r.cd = r.kind.spec().attack_cd;
                            r.attack_anim = 1.0;
                        } else if let Some((pi, pp)) = hit_p {
                            acts.push(Act::HitPlayer(*pi, r.damage, (*pp - r.pos).normalize_or_zero()));
                            r.cd = r.kind.spec().attack_cd;
                            r.attack_anim = 1.0;
                        } else if let Some((si, _)) = hit_s {
                            acts.push(Act::HitSentry(*si, r.damage));
                            r.cd = r.kind.spec().attack_cd;
                            r.attack_anim = 1.0;
                        }
                    }
                    if r.kind == RobotKind::Juggernaut {
                        r.volley -= DT;
                        r.summon -= DT;
                        if r.volley <= 0.0 && arena.clear_line(r.pos, tp, true) {
                            r.volley = 3.2;
                            r.attack_anim = 1.0;
                            for k in -3..=3 {
                                acts.push(Act::Bolt(r.pos + dir * 26.0, rot(dir, k as f32 * 0.16), r.damage * 0.5));
                            }
                        }
                        if r.summon <= 0.0 {
                            r.summon = 9.0;
                            acts.push(Act::Summon(r.pos));
                        }
                    }
                }
                RobotKind::Gunner => {
                    if r.cd <= 0.0 && dist < 330.0 && arena.clear_line(r.pos, tp, true) {
                        r.cd = r.kind.spec().attack_cd * gen_range(0.8, 1.25);
                        r.attack_anim = 1.0;
                        acts.push(Act::Bolt(r.pos + r.facing * 16.0, rot(dir, gen_range(-0.05, 0.05)), r.damage));
                    }
                }
                RobotKind::Bomber => {
                    if dist < r.radius + PLAYER_R + 18.0 {
                        r.fuse = Some(0.6);
                    }
                }
            }
        }
        for a in acts {
            match a {
                Act::HitPlayer(pi, dmg, dir) => {
                    self.hurt_player(pi, dmg);
                    self.sound(Sfx::Clank);
                    let p = &mut self.players[pi];
                    if p.state == PState::Up {
                        p.pos += dir * 6.0;
                        self.arena.collide_circle(&mut p.pos, PLAYER_R);
                    }
                }
                Act::HitSentry(si, dmg) => {
                    if let Some(s) = self.sentries.get_mut(si) {
                        s.hp -= dmg;
                        let pos = s.pos;
                        self.fx.sparks(pos, Vec2::ZERO, 4, Color::from_hex(0xffd27a));
                        self.sound(Sfx::Clank);
                    }
                }
                Act::Slam(pos, dmg) => {
                    self.fx.ring(pos, 10.0, 70.0, 0.35, Color::from_hex(0xffb070));
                    self.fx.smoke(pos, 8, 30.0);
                    self.shake = self.shake.max(9.0);
                    self.sound(Sfx::Slam);
                    for pi in 0..self.players.len() {
                        if self.players[pi].pos.distance(pos) < 62.0 {
                            self.hurt_player(pi, dmg);
                        }
                    }
                    for s in &mut self.sentries {
                        if s.pos.distance(pos) < 62.0 {
                            s.hp -= dmg * 2.0;
                        }
                    }
                }
                Act::Bolt(pos, dir, dmg) => {
                    self.add_shot(ShotKind::Bolt, pos, dir * 250.0, dmg, 3.0, Owner::Robot, 5.0);
                    self.sound(Sfx::Bolt);
                }
                Act::Summon(pos) => {
                    for k in 0..3 {
                        let at = pos + Vec2::from_angle(k as f32 * 2.1 + self.time) * 34.0;
                        if !self.arena.solid_at(at) {
                            self.spawn_robot(RobotKind::Skitter, Some(at));
                            self.fx.ring(at, 2.0, 18.0, 0.3, Color::from_hex(0xff5a4e));
                        }
                    }
                    self.sound(Sfx::Summon);
                }
            }
        }
    }

    pub fn damage_robot(&mut self, k: usize, dmg: f32, by: Option<usize>, push: Vec2) {
        let r = &mut self.robots[k];
        if r.dead {
            return;
        }
        r.hp -= dmg;
        r.flash = 0.08;
        let weight = match r.kind {
            RobotKind::Juggernaut => 0.05,
            RobotKind::Skitter => 1.4,
            _ => 1.0,
        };
        r.knock += push * weight;
        let pos = r.pos;
        if r.hp <= 0.0 {
            r.dead = true;
            r.killer = by;
        }
        self.fx.sparks(pos - vec2(0.0, 10.0), push, 3, Color::from_hex(0xffd27a));
        self.sound(Sfx::RobotHit);
    }

    /// Resolve explosions and destroyed robots until nothing else chains.
    fn settle(&mut self) {
        for _ in 0..12 {
            let mut any = false;
            while let Some(b) = self.booms.pop() {
                self.explode(b);
                any = true;
            }
            let mut gone = Vec::new();
            self.robots.retain(|r| {
                if r.dead {
                    gone.push(r.clone());
                }
                !r.dead
            });
            for r in gone {
                self.robot_destroyed(&r);
                any = true;
            }
            if !any {
                break;
            }
        }
    }

    fn robot_destroyed(&mut self, r: &Robot) {
        let spec = r.kind.spec();
        self.kills += 1;
        if let Some(k) = r.killer {
            self.players[k].kills += 1;
        }
        let metal = Color::from_hex(0x6b7480);
        self.fx.debris(r.pos, (r.radius / 2.0) as usize + 2, metal);
        self.fx.sparks(r.pos - vec2(0.0, 10.0), Vec2::ZERO, 10, Color::from_hex(0xffd27a));
        self.fx.smoke(r.pos, 3, r.radius * 1.4);
        self.fx.decal(r.pos, r.radius * 0.9, DecalKind::Oil);
        self.fx.decal(r.pos + vec2(gen_range(-6.0, 6.0), gen_range(-4.0, 4.0)), r.radius * 0.6, DecalKind::Scrap);
        match r.kind {
            RobotKind::Bomber => {
                self.booms.push(Boom { pos: r.pos, radius: 78.0, dmg_robots: 80.0, dmg_players: r.damage, owner: r.killer, kind: BoomKind::Fire });
            }
            RobotKind::Juggernaut => {
                self.booms.push(Boom { pos: r.pos, radius: 110.0, dmg_robots: 200.0, dmg_players: 0.0, owner: r.killer, kind: BoomKind::Fire });
                self.banner("JUGGERNAUT DOWN", "Nice teamwork!", Color::from_hex(0x6fe3a1));
                self.shake = self.shake.max(16.0);
            }
            _ => self.sound(Sfx::RobotDie),
        }
        // Scrap is shared team score; drops scale gently with the wave.
        let value = (spec.scrap as f32 * (1.0 + 0.05 * self.wave as f32)).round() as i64;
        let pieces = if r.kind == RobotKind::Juggernaut { 10 } else { 1 + (value / 12).min(2) as usize };
        for _ in 0..pieces {
            self.drop_pickup(r.pos, PickupKind::Scrap((value / pieces as i64).max(1)));
        }
        let anyone_hurt = self.players.iter().any(|p| p.state == PState::Up && p.hp < p.perks.max_hp * 0.5);
        if gen_range(0.0, 1.0) < if anyone_hurt { 0.08 } else { 0.035 } {
            self.drop_pickup(r.pos, PickupKind::Health);
        }
        let uses_ammo = self.players.iter().any(|p| p.weapons.iter().any(|w| w.ammo.is_some()));
        if uses_ammo && gen_range(0.0, 1.0) < 0.07 {
            self.drop_pickup(r.pos, PickupKind::Ammo);
        }
    }

    fn drop_pickup(&mut self, pos: Vec2, kind: PickupKind) {
        let vel = Vec2::from_angle(gen_range(0.0, std::f32::consts::TAU)) * gen_range(30.0, 90.0);
        self.pickups.push(Pickup { kind, pos, vel, life: 15.0, taken: false });
    }

    fn hit_drum(&mut self, k: usize, dmg: f32, by: Option<usize>) {
        let d = &mut self.drums[k];
        if !d.alive {
            return;
        }
        d.hp -= dmg;
        d.flash = 1.0;
        if d.hp <= 0.0 {
            d.alive = false;
            let pos = d.pos;
            self.booms.push(Boom { pos, radius: 88.0, dmg_robots: 95.0, dmg_players: 32.0, owner: by, kind: BoomKind::Fire });
        }
    }

    fn explode(&mut self, b: Boom) {
        match b.kind {
            BoomKind::Fire => {
                self.fx.explosion(b.pos, b.radius);
                self.shake = self.shake.max(b.radius / 8.0);
                self.sound(Sfx::Explosion);
            }
            BoomKind::Emp => {
                let c = Color::from_hex(0x5cf2e0);
                self.fx.ring(b.pos, 4.0, b.radius, 0.35, c);
                self.fx.ring(b.pos, 2.0, b.radius * 0.6, 0.25, Color::from_hex(0xd0fffa));
                for _ in 0..14 {
                    let d = Vec2::from_angle(gen_range(0.0, std::f32::consts::TAU));
                    self.fx.glow(b.pos + d * 6.0, d * gen_range(80.0, b.radius * 3.0), 3.0, 0.4, c);
                }
                self.shake = self.shake.max(4.0);
                self.sound(Sfx::EmpBlast);
            }
        }
        for k in 0..self.robots.len() {
            let r = &self.robots[k];
            let d = r.pos.distance(b.pos);
            if r.dead || d > b.radius + r.radius {
                continue;
            }
            let falloff = 1.0 - 0.5 * (d / (b.radius + r.radius));
            let dir = (r.pos - b.pos).normalize_or_zero();
            self.damage_robot(k, b.dmg_robots * falloff, b.owner, dir * 220.0);
            if b.kind == BoomKind::Emp {
                let r = &mut self.robots[k];
                r.stun = r.stun.max(if r.kind == RobotKind::Juggernaut { 0.7 } else { 2.2 });
                // A stunned bomber stops its countdown.
                r.fuse = None;
            }
        }
        if b.kind == BoomKind::Fire {
            for pi in 0..self.players.len() {
                let d = self.players[pi].pos.distance(b.pos);
                if d < b.radius + PLAYER_R && b.dmg_players > 0.0 {
                    self.hurt_player(pi, b.dmg_players * (1.0 - 0.5 * d / (b.radius + PLAYER_R)));
                }
            }
            for s in &mut self.sentries {
                if s.pos.distance(b.pos) < b.radius + SENTRY_R {
                    s.hp -= b.dmg_players * 1.5;
                }
            }
            for k in 0..self.drums.len() {
                if self.drums[k].alive && self.drums[k].pos.distance(b.pos) < b.radius + DRUM_R {
                    self.hit_drum(k, DRUM_HP, b.owner);
                }
            }
        }
    }

    // ----- shots ----------------------------------------------------------

    fn step_shots(&mut self) {
        for si in 0..self.shots.len() {
            let mut s = self.shots[si];
            if s.dead {
                continue;
            }
            s.life -= DT;
            if s.kind == ShotKind::Emp {
                s.vel *= 0.94;
                let next = s.pos + s.vel * DT;
                if self.arena.blocks_shot_at(vec2(next.x, s.pos.y)) {
                    s.vel.x = -s.vel.x * 0.6;
                }
                if self.arena.blocks_shot_at(vec2(s.pos.x, next.y)) {
                    s.vel.y = -s.vel.y * 0.6;
                }
                s.pos += s.vel * DT;
                // Detonate early on direct contact.
                let touching = self.robots.iter().any(|r| !r.dead && r.pos.distance(s.pos) < r.radius + 4.0);
                if s.life <= 0.0 || touching {
                    s.dead = true;
                    let Owner::Player(o) = s.owner else { unreachable!() };
                    let radius = 92.0 * self.players[o].perks.emp_radius;
                    self.booms.push(Boom { pos: s.pos, radius, dmg_robots: s.dmg, dmg_players: 0.0, owner: Some(o), kind: BoomKind::Emp });
                }
                self.shots[si] = s;
                continue;
            }
            let travel = s.vel * DT;
            let steps = (travel.length() / 7.0).ceil().max(1.0) as i32;
            let step = travel / steps as f32;
            'sub: for _ in 0..steps {
                s.pos += step;
                if self.arena.blocks_shot_at(s.pos) {
                    s.dead = true;
                    let c = if s.owner == Owner::Robot { Color::from_hex(0xff7a5c) } else { Color::from_hex(0xffe8a0) };
                    self.fx.sparks(s.pos - step, -s.vel, 4, c);
                    if s.kind != ShotKind::Pellet {
                        self.sound(Sfx::Ricochet);
                    }
                    break 'sub;
                }
                match s.owner {
                    Owner::Player(o) => {
                        if let Some(k) = self.robots.iter().position(|r| !r.dead && r.pos.distance(s.pos) < r.radius + s.radius) {
                            let push = s.vel.normalize_or_zero() * if s.kind == ShotKind::Pellet { 90.0 } else { 45.0 };
                            self.damage_robot(k, s.dmg, Some(o), push);
                            s.dead = true;
                            break 'sub;
                        }
                        if let Some(k) = self.drums.iter().position(|d| d.alive && d.pos.distance(s.pos) < DRUM_R + s.radius) {
                            self.hit_drum(k, s.dmg, Some(o));
                            s.dead = true;
                            break 'sub;
                        }
                        if self.cfg.friendly_fire && s.kind != ShotKind::SentryRound {
                            let hit = (0..self.players.len()).find(|&pi| {
                                let p = &self.players[pi];
                                pi != o && p.state == PState::Up && p.pos.distance(s.pos) < PLAYER_R + s.radius
                            });
                            if let Some(pi) = hit {
                                self.hurt_player(pi, s.dmg * 0.35);
                                s.dead = true;
                                break 'sub;
                            }
                        }
                    }
                    Owner::Robot => {
                        let hit = (0..self.players.len()).find(|&pi| {
                            let p = &self.players[pi];
                            p.state == PState::Up && !p.dashing() && p.pos.distance(s.pos) < PLAYER_R + s.radius
                        });
                        if let Some(pi) = hit {
                            self.hurt_player(pi, s.dmg);
                            s.dead = true;
                            break 'sub;
                        }
                        if let Some(sen) = self.sentries.iter_mut().find(|x| !x.dead && x.pos.distance(s.pos) < SENTRY_R + s.radius) {
                            sen.hp -= s.dmg;
                            s.dead = true;
                            break 'sub;
                        }
                        if let Some(k) = self.drums.iter().position(|d| d.alive && d.pos.distance(s.pos) < DRUM_R + s.radius) {
                            self.hit_drum(k, s.dmg, None);
                            s.dead = true;
                            break 'sub;
                        }
                    }
                }
            }
            if s.life <= 0.0 {
                s.dead = true;
            }
            self.shots[si] = s;
        }
        self.shots.retain(|s| !s.dead);
    }

    // ----- crowding ---------------------------------------------------------

    fn separate(&mut self) {
        let n = self.robots.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = self.robots.split_at_mut(j);
                let (ri, rj) = (&mut a[i], &mut b[0]);
                let d = rj.pos - ri.pos;
                let min = ri.radius + rj.radius;
                let d2 = d.length_squared();
                if d2 < min * min && d2 > 1e-6 {
                    let dist = d2.sqrt();
                    let push = d / dist * (min - dist) * 0.5;
                    ri.pos -= push;
                    rj.pos += push;
                }
            }
        }
        for r in &mut self.robots {
            for p in &mut self.players {
                if p.state != PState::Up {
                    continue;
                }
                let d = r.pos - p.pos;
                let min = r.radius + PLAYER_R;
                let dist = d.length();
                if dist < min && dist > 1e-4 {
                    if r.kind == RobotKind::Juggernaut {
                        p.pos -= d / dist * (min - dist);
                    } else {
                        r.pos += d / dist * (min - dist);
                    }
                }
            }
            for s in &self.sentries {
                let d = r.pos - s.pos;
                let min = r.radius + SENTRY_R;
                let dist = d.length();
                if dist < min && dist > 1e-4 {
                    r.pos += d / dist * (min - dist);
                }
            }
            for dr in &self.drums {
                let d = r.pos - dr.pos;
                let min = r.radius + DRUM_R;
                let dist = d.length();
                if dr.alive && dist < min && dist > 1e-4 {
                    r.pos += d / dist * (min - dist);
                }
            }
            self.arena.collide_circle(&mut r.pos, r.radius);
        }
        if self.players.len() == 2 {
            let (a, b) = self.players.split_at_mut(1);
            let (p, q) = (&mut a[0], &mut b[0]);
            let d = q.pos - p.pos;
            let dist = d.length();
            if p.state == PState::Up && q.state == PState::Up && dist < PLAYER_R * 2.0 && dist > 1e-4 {
                let push = d / dist * (PLAYER_R * 2.0 - dist) * 0.5;
                p.pos -= push;
                q.pos += push;
            }
        }
        for p in &mut self.players {
            for dr in &self.drums {
                let d = p.pos - dr.pos;
                let min = PLAYER_R + DRUM_R;
                let dist = d.length();
                if dr.alive && dist < min && dist > 1e-4 {
                    p.pos += d / dist * (min - dist);
                }
            }
            self.arena.collide_circle(&mut p.pos, PLAYER_R);
        }
    }

    // ----- pickups ----------------------------------------------------------

    fn step_pickups(&mut self) {
        let vacuum = matches!(self.phase, Phase::Cleared(_));
        let mut got = Vec::new();
        for (k, pk) in self.pickups.iter_mut().enumerate() {
            pk.life -= DT;
            pk.vel *= 0.9;
            let nearest = self
                .players
                .iter()
                .filter(|p| p.state == PState::Up)
                .min_by(|a, b| a.pos.distance(pk.pos).total_cmp(&b.pos.distance(pk.pos)));
            if let Some(p) = nearest {
                let d = p.pos - pk.pos;
                let magnet = match pk.kind {
                    PickupKind::Scrap(_) => 90.0,
                    _ => 40.0,
                };
                if vacuum || d.length() < magnet {
                    pk.vel = pk.vel.lerp(d.normalize_or_zero() * 340.0, 0.2);
                }
                if d.length() < 18.0 {
                    pk.taken = true;
                    got.push((k, p.idx));
                }
            }
            pk.pos += pk.vel * DT;
            self.arena.collide_circle(&mut pk.pos, 4.0);
        }
        for (k, pi) in got {
            let pk = self.pickups[k].clone();
            let p = &mut self.players[pi];
            match pk.kind {
                PickupKind::Scrap(v) => {
                    self.scrap += v;
                    self.sounds.push(Sfx::Pickup);
                }
                PickupKind::Ammo => {
                    for w in &mut p.weapons {
                        w.refill(0.35);
                    }
                    self.fx.text(pk.pos - vec2(0.0, 20.0), "AMMO", Color::from_hex(0x9be15d), 14.0);
                    self.sounds.push(Sfx::Ammo);
                }
                PickupKind::Health => {
                    p.hp = (p.hp + 30.0).min(p.perks.max_hp);
                    self.fx.text(pk.pos - vec2(0.0, 20.0), "+30", Color::from_hex(0xff8080), 14.0);
                    self.sounds.push(Sfx::Heal);
                }
            }
        }
        self.pickups.retain(|p| !p.taken && p.life > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> [PlayerInput; 2] {
        [PlayerInput::default(); 2]
    }

    #[test]
    fn first_wave_spawns_and_robots_reach_the_players() {
        let mut w = World::new(Config { players: 1, ..Config::default() });
        for _ in 0..60 * 20 {
            w.step(&idle());
        }
        assert!(w.wave >= 1);
        // An idle player gets hurt or downed by the first wave.
        let p = &w.players[0];
        assert!(p.hp < p.perks.max_hp || p.state != PState::Up, "robots never reached the player");
    }

    #[test]
    fn shooting_clears_waves_and_offers_cards() {
        let mut w = World::new(Config { players: 2, arena: 3, ..Config::default() });
        let mut offered = false;
        for t in 0..60 * 120 {
            for p in &mut w.players {
                p.invuln = 1.0;
                p.state = PState::Up;
            }
            // Aim each player at the nearest robot and hold fire.
            let mut inp = idle();
            for (i, p) in w.players.iter().enumerate() {
                if let Some(r) = w.robots.iter().min_by(|a, b| a.pos.distance(p.pos).total_cmp(&b.pos.distance(p.pos))) {
                    inp[i].aim = (r.pos - p.pos).try_normalize();
                    inp[i].fire = true;
                }
                inp[i].confirm = t % 40 == 0;
            }
            w.step(&inp);
            if matches!(w.phase, Phase::Upgrades(_)) {
                offered = true;
                assert_eq!(w.picks.len(), 2);
                assert!(w.picks.iter().all(|p| p.options.len() == 3));
            }
            if w.wave >= 3 {
                break;
            }
        }
        assert!(offered, "never reached the upgrade screen");
        assert!(w.wave >= 3, "stuck on wave {}", w.wave);
        assert!(w.scrap > 0);
        assert!(w.players.iter().all(|p| p.weapons.len() >= 2), "first picks should include a weapon");
    }

    #[test]
    fn downed_partner_can_be_revived() {
        let mut w = World::new(Config { players: 2, ..Config::default() });
        w.players[1].invuln = 0.0;
        w.hurt_player(1, 500.0);
        assert_eq!(w.players[1].state, PState::Down);
        w.players[0].pos = w.players[1].pos + vec2(20.0, 0.0);
        for _ in 0..(REVIVE_TIME / DT) as usize + 5 {
            w.players[0].pos = w.players[1].pos + vec2(20.0, 0.0);
            w.players[0].invuln = 1.0;
            w.step(&idle());
        }
        assert_eq!(w.players[1].state, PState::Up);
        assert!(!matches!(w.phase, Phase::GameOver(_)));
    }

    #[test]
    fn solo_down_is_game_over() {
        let mut w = World::new(Config { players: 1, ..Config::default() });
        w.players[0].invuln = 0.0;
        w.hurt_player(0, 500.0);
        w.step(&idle());
        assert!(matches!(w.phase, Phase::GameOver(_)));
    }

    #[test]
    fn drum_chain_reaction() {
        let mut w = World::new(Config { players: 1, arena: 0, ..Config::default() });
        let a = w.drums[0].pos;
        w.drums[1].pos = a + vec2(40.0, 0.0);
        w.hit_drum(0, 100.0, None);
        w.settle();
        assert!(!w.drums[0].alive && !w.drums[1].alive);
    }
}
