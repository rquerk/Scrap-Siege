//! Screens: title menu → game → results.

use macroquad::prelude::*;

use crate::arena::{ARENA_COUNT, ARENAS, Arena};
use crate::art::{self, LOOKS};
use crate::audio::{Audio, Sfx};
use crate::game::{Config, DT, Difficulty, PState, Phase, World};
use crate::hud;
use crate::input::{self, Inputs};
use crate::render;
use crate::view::{HUD_H, VH, VW, View, alpha, rgb, rgba};

const MAX_STEPS_PER_FRAME: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Players,
    Arena,
    Difficulty,
    FriendlyFire,
    AimLock,
    Crew1,
    Crew2,
    Pads,
    Start,
    Quit,
}

const ITEMS: [Item; 10] = [
    Item::Start,
    Item::Players,
    Item::Arena,
    Item::Difficulty,
    Item::Crew1,
    Item::Crew2,
    Item::FriendlyFire,
    Item::AimLock,
    Item::Pads,
    Item::Quit,
];

struct Menu {
    cursor: usize,
    preview: Arena,
    t: f32,
}

impl Menu {
    fn new(cfg: &Config) -> Menu {
        Menu { cursor: 0, preview: Arena::load(cfg.arena), t: 0.0 }
    }

    fn visible(&self, cfg: &Config, it: Item) -> bool {
        !(cfg.players < 2 && matches!(it, Item::Crew2 | Item::FriendlyFire))
            // the browser can't quit, and has no gamepads yet (see input.rs)
            && !(cfg!(target_arch = "wasm32") && matches!(it, Item::Quit | Item::Pads))
    }

    /// Returns `Some(true)` to start a game, `Some(false)` to quit.
    fn frame(&mut self, cfg: &mut Config, inputs: &mut Inputs, audio: &mut Audio) -> Option<bool> {
        self.t += get_frame_time();
        inputs.poll(1);
        let nav = inputs.menu();
        let items: Vec<Item> = ITEMS.iter().copied().filter(|i| self.visible(cfg, *i)).collect();
        self.cursor = self.cursor.min(items.len() - 1);
        let now = get_time();
        if nav.up {
            self.cursor = (self.cursor + items.len() - 1) % items.len();
            audio.play(Sfx::Click, now);
        }
        if nav.down {
            self.cursor = (self.cursor + 1) % items.len();
            audio.play(Sfx::Click, now);
        }
        let d = if nav.left { -1 } else if nav.right { 1 } else { 0 };
        let wrap = |v: usize, n: usize| (v as i32 + d).rem_euclid(n as i32) as usize;
        let item = items[self.cursor];
        if d != 0 {
            audio.play(Sfx::Click, now);
            match item {
                Item::Players => cfg.players = if cfg.players == 1 { 2 } else { 1 },
                Item::Arena => {
                    cfg.arena = wrap(cfg.arena, ARENA_COUNT);
                    self.preview = Arena::load(cfg.arena);
                }
                Item::Difficulty => {
                    let i = Difficulty::ALL.iter().position(|x| *x == cfg.difficulty).unwrap_or(1);
                    cfg.difficulty = Difficulty::ALL[wrap(i, 3)];
                }
                Item::FriendlyFire => cfg.friendly_fire = !cfg.friendly_fire,
                Item::AimLock => cfg.aim_lock = !cfg.aim_lock,
                Item::Crew1 => cfg.looks[0] = wrap(cfg.looks[0], LOOKS.len()),
                Item::Crew2 => cfg.looks[1] = wrap(cfg.looks[1], LOOKS.len()),
                Item::Pads => inputs.swap_pads = !inputs.swap_pads,
                _ => {}
            }
        }
        let quit_key = is_key_pressed(KeyCode::Escape) && !cfg!(target_arch = "wasm32");
        self.draw(cfg, inputs, &items);
        if nav.confirm {
            match item {
                Item::Start => {
                    audio.play(Sfx::Confirm, now);
                    return Some(true);
                }
                Item::Quit => return Some(false),
                _ => {}
            }
        }
        if quit_key {
            return Some(false);
        }
        None
    }

    fn draw(&self, cfg: &Config, inputs: &Inputs, items: &[Item]) {
        clear_background(BLACK);
        let v = View::fit();
        v.rect(0.0, 0.0, VW, VH, rgb(0x101318));
        // Hazard stripes along the bottom.
        for k in 0..40 {
            let x = k as f32 * 28.0 - (self.t * 20.0) % 28.0;
            v.quad(vec2(x, VH - 14.0), vec2(x + 14.0, VH - 14.0), vec2(x + 4.0, VH), vec2(x - 10.0, VH), rgba(0xf2c14e, 0.5));
        }
        v.text_sh("SCRAP SIEGE", 48.0, 82.0, 64.0, rgb(0xffc857));
        v.text("Humans vs. the robot uprising  -  local co-op", 52.0, 108.0, 18.0, rgb(0x9aa3ad));

        let label = |it: Item| -> (String, String) {
            match it {
                Item::Start => ("START".into(), String::new()),
                Item::Players => ("Players".into(), if cfg.players == 1 { "1 - solo".into() } else { "2 - co-op".into() }),
                Item::Arena => ("Arena".into(), ARENAS[cfg.arena].name.into()),
                Item::Difficulty => ("Difficulty".into(), cfg.difficulty.name().into()),
                Item::FriendlyFire => ("Friendly fire".into(), if cfg.friendly_fire { "On" } else { "Off" }.into()),
                Item::AimLock => ("Keyboard aim".into(), if cfg.aim_lock { "Hold while firing" } else { "Follow movement" }.into()),
                Item::Crew1 => (if cfg.players == 1 { "Survivor".into() } else { "P1 survivor".into() }, crew(cfg.looks[0])),
                Item::Crew2 => ("P2 survivor".into(), crew(cfg.looks[1])),
                Item::Pads => {
                    let n = inputs.pad_count();
                    let val = if n == 0 {
                        "none connected".into()
                    } else if inputs.swap_pads {
                        format!("{n} found - pad 1 is P2")
                    } else {
                        format!("{n} found - pad 1 is P1")
                    };
                    ("Gamepads".into(), val)
                }
                Item::Quit => ("Quit".into(), String::new()),
            }
        };
        for (k, it) in items.iter().enumerate() {
            let y = 160.0 + k as f32 * 30.0;
            let sel = k == self.cursor;
            let col = if sel { rgb(0xffc857) } else { rgb(0xd0d5dd) };
            if sel {
                v.rect(40.0, y - 21.0, 470.0, 28.0, rgba(0xffffff, 0.06));
                v.rect(40.0, y - 21.0, 4.0, 28.0, rgb(0xffc857));
            }
            let (k_, val) = label(*it);
            let size = if *it == Item::Start { 26.0 } else { 20.0 };
            v.text_sh(&k_, 56.0, y, size, col);
            if !val.is_empty() {
                v.text_sh(&format!("<  {val}  >"), 230.0, y, 20.0, col);
            }
        }

        // Arena preview.
        let (mx, my, cell) = (560.0, 150.0, 12.0);
        render::draw_minimap(v, &self.preview, mx, my, cell);
        v.text_sh(ARENAS[cfg.arena].name, mx, my - 12.0, 20.0, WHITE);
        v.text(ARENAS[cfg.arena].blurb, mx, my + 17.0 * cell + 22.0, 16.0, rgb(0x9aa3ad));

        // Crew preview.
        let crew_y = my + 17.0 * cell + 110.0;
        for i in 0..cfg.players {
            let x = mx + 60.0 + i as f32 * 150.0;
            let mut p = crate::game::Player::preview(i, cfg.looks[i]);
            p.pos = vec2(x, crew_y);
            p.aim = Vec2::from_angle(self.t * 0.8 + i as f32 * 1.5);
            p.walk = self.t * 6.0;
            p.vel = vec2(1.0, 0.0) * 10.0;
            let fv = View { s: v.s * 1.6, ox: v.ox + x * v.s * (1.0 - 1.6) + 0.0, oy: v.oy + crew_y * v.s * (1.0 - 1.6) };
            art::draw_player(fv, &p, self.t);
            let look = &LOOKS[cfg.looks[i]];
            v.text_center(&format!("P{} {} - {}", i + 1, look.name, look.role), x, crew_y + 24.0, 15.0, art::team_color(i));
        }

        let mut help: Vec<&str> = if cfg.players == 1 { vec![input::HELP_SOLO, input::HELP_PAD] } else { vec![input::HELP_P1, input::HELP_P2, input::HELP_PAD] };
        if cfg!(target_arch = "wasm32") {
            help.retain(|h| *h != input::HELP_PAD);
        }
        for (k, h) in help.iter().enumerate() {
            v.text(h, 48.0, 500.0 + k as f32 * 20.0, 15.0, rgb(0x8a929e));
        }
        v.text("Up/Down select   Left/Right change   Enter start", 48.0, 570.0, 15.0, rgb(0x6a7280));
    }
}

fn crew(look: usize) -> String {
    let l = &LOOKS[look % LOOKS.len()];
    format!("{} ({})", l.name, l.role)
}

struct Session {
    world: World,
    acc: f64,
    paused: bool,
}

impl Session {
    fn new(cfg: &Config) -> Session {
        Session { world: World::new(cfg.clone()), acc: 0.0, paused: false }
    }

    /// Returns false when the players quit to the menu.
    fn frame(&mut self, inputs: &mut Inputs, audio: &mut Audio) -> bool {
        let n = self.world.players.len();
        inputs.poll(n);
        let nav = inputs.menu();
        let in_cards = matches!(self.world.phase, Phase::Upgrades(_));
        if self.paused {
            if is_key_pressed(KeyCode::Escape) || nav.back {
                return false;
            }
            if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Enter) || nav.pause {
                self.paused = false;
                inputs.reset();
            }
        } else if nav.pause && !matches!(self.world.phase, Phase::GameOver(_)) {
            self.paused = true;
            self.acc = 0.0;
        }
        audio.begin_frame();
        if !self.paused {
            self.acc += (get_frame_time() as f64).min(0.1);
            let mut steps = 0;
            while self.acc >= DT as f64 && steps < MAX_STEPS_PER_FRAME {
                let inp = inputs.take();
                self.world.step(&inp);
                self.acc -= DT as f64;
                steps += 1;
            }
            if steps == MAX_STEPS_PER_FRAME {
                self.acc = 0.0;
            }
        }
        let now = get_time();
        for s in std::mem::take(&mut self.world.sounds) {
            audio.play(s, now);
        }
        let _ = in_cards;
        self.draw();
        true
    }

    fn draw(&self) {
        clear_background(BLACK);
        let v = View::fit();
        v.rect(0.0, 0.0, VW, VH, rgb(0x0b0d10));
        let w = &self.world;
        let sh = w.shake;
        let (dx, dy) = ((w.time * 91.0).sin() * sh * 0.5, (w.time * 77.0).cos() * sh * 0.5);
        let av = v.offset(dx, HUD_H + dy);
        render::draw_world(av, w);
        render::draw_vignette(av);
        if w.fx.screen_flash > 0.0 {
            av.rect(0.0, 0.0, crate::arena::PX_W, crate::arena::PX_H, rgba(0xfff4d6, w.fx.screen_flash * 0.25));
        }
        let ov = v.offset(0.0, HUD_H);
        hud::draw_arena_overlay(ov, w);
        hud::draw_upgrades(ov, w);
        if self.paused {
            hud::draw_pause(ov);
        }
        hud::draw_hud(v, w);
    }

    fn finished(&self) -> bool {
        matches!(self.world.phase, Phase::GameOver(t) if t > 3.0)
    }
}

struct Results {
    lines: Vec<(String, Color)>,
    wave: u32,
}

impl Results {
    fn from(w: &World, best: u32) -> Results {
        let mut lines = vec![
            (format!("{}  -  {}", w.arena.name, w.cfg.difficulty.name()), rgb(0x9aa3ad)),
            (format!("Reached wave {}", w.wave), rgb(0xffc857)),
            (format!("Scrap collected: {}", w.scrap), rgb(0xd9b44a)),
            (format!("Robots scrapped: {}", w.kills), WHITE),
        ];
        for p in &w.players {
            let look = &LOOKS[p.look % LOOKS.len()];
            let mut s = format!("P{} {}: {} kills", p.idx + 1, look.name, p.kills);
            if w.coop() {
                s += &format!(", {} revives, downed {}x", p.revives, p.downs);
            }
            lines.push((s, art::team_color(p.idx)));
        }
        if best > 0 {
            lines.push((format!("Best on this arena: wave {best}"), rgb(0x6fe3a1)));
        }
        Results { lines, wave: w.wave }
    }

    /// `Some(true)`: play again, `Some(false)`: back to menu.
    fn frame(&self, inputs: &mut Inputs) -> Option<bool> {
        inputs.poll(1);
        let nav = inputs.menu();
        clear_background(BLACK);
        let v = View::fit();
        v.rect(0.0, 0.0, VW, VH, rgb(0x101318));
        v.text_center("OVERRUN", VW / 2.0, 130.0, 64.0, rgb(0xff5a4e));
        for (k, (l, c)) in self.lines.iter().enumerate() {
            v.text_center(l, VW / 2.0, 200.0 + k as f32 * 32.0, 22.0, *c);
        }
        let _ = self.wave;
        v.text_center("Enter: play again      Esc: menu", VW / 2.0, 520.0, 18.0, rgb(0x9aa3ad));
        if nav.back {
            Some(false)
        } else if nav.confirm {
            Some(true)
        } else {
            None
        }
    }
}

enum Screen {
    Menu(Menu),
    Game(Box<Session>),
    Results(Results),
}

pub async fn run() {
    let mut audio = Audio::load().await;
    let mut inputs = Inputs::new();
    let mut cfg = Config::default();
    if autoplay::run(&cfg, &mut audio).await {
        return;
    }
    let mut best = [0u32; ARENA_COUNT];
    let mut screen = Screen::Menu(Menu::new(&cfg));
    loop {
        let next = match &mut screen {
            Screen::Menu(m) => match m.frame(&mut cfg, &mut inputs, &mut audio) {
                Some(true) => {
                    inputs.reset();
                    Some(Screen::Game(Box::new(Session::new(&cfg))))
                }
                Some(false) => break,
                None => None,
            },
            Screen::Game(g) => {
                if !g.frame(&mut inputs, &mut audio) {
                    Some(Screen::Menu(Menu::new(&cfg)))
                } else if g.finished() {
                    let b = &mut best[cfg.arena];
                    *b = (*b).max(g.world.wave);
                    Some(Screen::Results(Results::from(&g.world, *b)))
                } else {
                    None
                }
            }
            Screen::Results(r) => match r.frame(&mut inputs) {
                Some(true) => {
                    inputs.reset();
                    Some(Screen::Game(Box::new(Session::new(&cfg))))
                }
                Some(false) => Some(Screen::Menu(Menu::new(&cfg))),
                None => None,
            },
        };
        if let Some(n) = next {
            screen = n;
        }
        next_frame().await;
    }
}

/// Scripted runs that save a screenshot, for checking visuals without playing:
/// `SCRAP_SIEGE_SHOT="arena=2;players=2;frames=900;shot=out.png"`.
/// Add `menu=1` to capture the title screen or `cards=1` for the upgrade screen.
mod autoplay {
    use super::*;

    pub async fn run(cfg: &Config, audio: &mut Audio) -> bool {
        let Ok(spec) = std::env::var("SCRAP_SIEGE_SHOT") else { return false };
        let mut cfg = cfg.clone();
        let (mut frames, mut shot, mut menu, mut cards) = (600u32, String::from("shot.png"), false, false);
        for kv in spec.split(';') {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            match k {
                "arena" => cfg.arena = v.parse().unwrap_or(0) % ARENA_COUNT,
                "players" => cfg.players = v.parse().unwrap_or(2),
                "frames" => frames = v.parse().unwrap_or(600),
                "shot" => shot = v.to_string(),
                "menu" => menu = v == "1",
                "cards" => cards = v == "1",
                _ => {}
            }
        }
        audio.muted = true;
        let mut inputs = Inputs::new();
        if menu {
            let m = Menu::new(&cfg);
            for k in 0..30 {
                m.draw(&cfg, &inputs, &ITEMS);
                if k == 29 {
                    get_screen_data().export_png(&shot);
                }
                next_frame().await;
            }
            let _ = &mut inputs;
            return true;
        }
        let mut s = Session::new(&cfg);
        for f in 0..frames {
            // Simple bots: aim at the closest robot, fire, and strafe a little.
            let mut inp = [crate::input::PlayerInput::default(); 2];
            let w = &mut s.world;
            for p in &mut w.players {
                p.invuln = 1.0;
                if p.state != PState::Up {
                    p.state = PState::Up;
                    p.hp = 50.0;
                }
            }
            for (i, p) in w.players.iter().enumerate() {
                if let Some(r) = w.robots.iter().min_by(|a, b| a.pos.distance(p.pos).total_cmp(&b.pos.distance(p.pos))) {
                    inp[i].aim = (r.pos - p.pos).try_normalize();
                    inp[i].fire = true;
                }
                inp[i].mv = Vec2::from_angle(f as f32 * 0.02 + i as f32 * 3.0) * 0.6;
                inp[i].next = f % 400 == 200;
                inp[i].confirm = !cards && f % 30 == 0;
            }
            w.step(&inp);
            if cards && matches!(w.phase, Phase::Upgrades(t) if t > 0.6) {
                break;
            }
            let _ = alpha(WHITE, 1.0);
        }
        for k in 0..3 {
            s.draw();
            if k == 2 {
                get_screen_data().export_png(&shot);
            }
            next_frame().await;
        }
        true
    }
}
