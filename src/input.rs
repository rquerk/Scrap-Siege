//! Keyboard and gamepad input for one or two local players.
//!
//! Held states (movement, fire) are sampled every frame; presses are latched
//! until the next simulation tick consumes them, so a quick tap between two
//! ticks is never lost.
//!
//! Gamepads go through gilrs, on desktop builds only: in the browser gilrs needs wasm-bindgen,
//! which macroquad's JS loader doesn't provide, so the web build has keyboard input only.

#[cfg(not(target_arch = "wasm32"))]
use gilrs::{Axis, Button, EventType, Gilrs};
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerInput {
    pub mv: Vec2,
    /// Twin-stick aim from a gamepad's right stick.
    pub aim: Option<Vec2>,
    pub fire: bool,
    // Presses (edges):
    pub dash: bool,
    pub next: bool,
    pub prev: bool,
    pub select: Option<usize>,
    pub up: bool,
    pub down: bool,
    pub confirm: bool,
}

impl PlayerInput {
    fn latch(&mut self, o: &PlayerInput) {
        self.dash |= o.dash;
        self.next |= o.next;
        self.prev |= o.prev;
        self.up |= o.up;
        self.down |= o.down;
        self.confirm |= o.confirm;
        if o.select.is_some() {
            self.select = o.select;
        }
    }

    fn clear_presses(&mut self) {
        self.dash = false;
        self.next = false;
        self.prev = false;
        self.up = false;
        self.down = false;
        self.confirm = false;
        self.select = None;
    }
}

/// Menu navigation from any keyboard key or gamepad.
#[derive(Clone, Copy, Debug, Default)]
pub struct MenuNav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
    pub pause: bool,
}

struct KeySet {
    up: &'static [KeyCode],
    down: &'static [KeyCode],
    left: &'static [KeyCode],
    right: &'static [KeyCode],
    fire: &'static [KeyCode],
    dash: &'static [KeyCode],
    prev: &'static [KeyCode],
    next: &'static [KeyCode],
    numbers: bool,
}

use KeyCode::*;

const SOLO: KeySet = KeySet {
    up: &[W, Up],
    down: &[S, Down],
    left: &[A, Left],
    right: &[D, Right],
    fire: &[Space, J, RightControl],
    dash: &[LeftShift, RightShift, K],
    prev: &[Q, Comma],
    next: &[E, Period],
    numbers: true,
};

const COOP_P1: KeySet = KeySet {
    up: &[W],
    down: &[S],
    left: &[A],
    right: &[D],
    fire: &[Space],
    dash: &[LeftShift],
    prev: &[Q],
    next: &[E],
    numbers: false,
};

const COOP_P2: KeySet = KeySet {
    up: &[Up],
    down: &[Down],
    left: &[Left],
    right: &[Right],
    fire: &[M, RightControl, Kp0],
    dash: &[Comma, RightShift, KpDecimal],
    prev: &[Period],
    next: &[Slash],
    numbers: false,
};

pub const HELP_SOLO: &str = "Move WASD/arrows   Fire Space/J   Dash Shift/K   Weapon Q/E or 1-7   Pause P/Esc";
pub const HELP_P1: &str = "P1: move WASD, fire Space, dash L-Shift, weapon Q/E";
pub const HELP_P2: &str = "P2: move arrows, fire M (or R-Ctrl), dash , (or R-Shift), weapon . and /";
pub const HELP_PAD: &str = "Gamepad: left stick move, right stick aim + fire (or A / RT), dash B / LT, weapon LB/RB";

fn any_down(keys: &[KeyCode]) -> bool {
    keys.iter().any(|k| is_key_down(*k))
}

fn any_pressed(keys: &[KeyCode]) -> bool {
    keys.iter().any(|k| is_key_pressed(*k))
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))] // no gamepads in the browser yet
#[derive(Clone, Copy, Default)]
struct PadPresses {
    dash: bool,
    next: bool,
    prev: bool,
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    confirm: bool,
    back: bool,
    pause: bool,
}

pub struct Inputs {
    #[cfg(not(target_arch = "wasm32"))]
    gilrs: Option<Gilrs>,
    pending: [PlayerInput; 2],
    /// Gamepad ids in connection order.
    pads: Vec<usize>,
    pad_frame: Vec<PadPresses>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))] // no gamepads in the browser yet
    stick_prev: Vec<Vec2>,
    /// When set, the first gamepad controls player 2.
    pub swap_pads: bool,
}

impl Inputs {
    pub fn new() -> Inputs {
        Inputs {
            #[cfg(not(target_arch = "wasm32"))]
            gilrs: Gilrs::new().ok(),
            pending: Default::default(),
            pads: Vec::new(),
            pad_frame: Vec::new(),
            stick_prev: Vec::new(),
            swap_pads: false,
        }
    }

    pub fn pad_count(&self) -> usize {
        self.pads.len()
    }

    /// Which player a gamepad slot drives.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))] // no gamepads in the browser yet
    fn pad_player(&self, slot: usize, players: usize) -> Option<usize> {
        if players <= 1 {
            return Some(0);
        }
        let p = if self.swap_pads { slot ^ 1 } else { slot };
        (p < 2).then_some(p)
    }

    /// Sample devices; call once per rendered frame.
    pub fn poll(&mut self, players: usize) {
        self.poll_pads();
        let layouts: [&KeySet; 2] = if players <= 1 { [&SOLO, &SOLO] } else { [&COOP_P1, &COOP_P2] };
        for i in 0..players.clamp(1, 2) {
            let ks = layouts[i];
            let mut now = PlayerInput::default();
            let mut mv = vec2(0.0, 0.0);
            if any_down(ks.left) {
                mv.x -= 1.0;
            }
            if any_down(ks.right) {
                mv.x += 1.0;
            }
            if any_down(ks.up) {
                mv.y -= 1.0;
            }
            if any_down(ks.down) {
                mv.y += 1.0;
            }
            now.mv = mv.normalize_or_zero();
            now.fire = any_down(ks.fire);
            now.dash = any_pressed(ks.dash);
            now.next = any_pressed(ks.next);
            now.prev = any_pressed(ks.prev);
            now.up = any_pressed(ks.up);
            now.down = any_pressed(ks.down);
            now.confirm = any_pressed(ks.fire);
            if ks.numbers {
                let nums = [Key1, Key2, Key3, Key4, Key5, Key6, Key7];
                now.select = nums.iter().position(|k| is_key_pressed(*k));
            }
            self.merge_pads(i, players, &mut now);
            let p = &mut self.pending[i];
            p.mv = now.mv;
            p.aim = now.aim;
            p.fire = now.fire;
            p.latch(&now);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn merge_pads(&self, _player: usize, _players: usize, _now: &mut PlayerInput) {}

    #[cfg(target_arch = "wasm32")]
    fn poll_pads(&mut self) {}

    #[cfg(not(target_arch = "wasm32"))]
    fn merge_pads(&self, player: usize, players: usize, now: &mut PlayerInput) {
        let Some(g) = &self.gilrs else { return };
        for (slot, &id) in self.pads.iter().enumerate() {
            if self.pad_player(slot, players) != Some(player) {
                continue;
            }
            let Some(gp) = g.gamepads().find(|(gid, _)| usize::from(*gid) == id).map(|(_, gp)| gp) else { continue };
            let mut stick = vec2(gp.value(Axis::LeftStickX), -gp.value(Axis::LeftStickY));
            if gp.is_pressed(Button::DPadLeft) {
                stick.x = -1.0;
            }
            if gp.is_pressed(Button::DPadRight) {
                stick.x = 1.0;
            }
            if gp.is_pressed(Button::DPadUp) {
                stick.y = -1.0;
            }
            if gp.is_pressed(Button::DPadDown) {
                stick.y = 1.0;
            }
            if stick.length() > 0.25 {
                now.mv = stick.clamp_length_max(1.0);
            }
            let right = vec2(gp.value(Axis::RightStickX), -gp.value(Axis::RightStickY));
            if right.length() > 0.35 {
                now.aim = right.try_normalize();
                if right.length() > 0.6 {
                    now.fire = true;
                }
            }
            if gp.is_pressed(Button::South) || gp.is_pressed(Button::RightTrigger2) {
                now.fire = true;
            }
            let pr = self.pad_frame[slot];
            now.dash |= pr.dash;
            now.next |= pr.next;
            now.prev |= pr.prev;
            now.up |= pr.up;
            now.down |= pr.down;
            now.confirm |= pr.confirm;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn poll_pads(&mut self) {
        let Some(g) = &mut self.gilrs else { return };
        let mut ids: Vec<usize> = g.gamepads().filter(|(_, gp)| gp.is_connected()).map(|(id, _)| usize::from(id)).collect();
        ids.sort_unstable();
        if ids != self.pads {
            self.pads = ids;
            self.stick_prev = vec![Vec2::ZERO; self.pads.len()];
        }
        self.pad_frame = vec![PadPresses::default(); self.pads.len()];
        while let Some(ev) = g.next_event() {
            let Some(slot) = self.pads.iter().position(|&p| p == usize::from(ev.id)) else { continue };
            if let EventType::ButtonPressed(b, _) = ev.event {
                let f = &mut self.pad_frame[slot];
                match b {
                    Button::East | Button::LeftTrigger2 => {
                        f.dash = true;
                        f.back |= b == Button::East;
                    }
                    Button::RightTrigger | Button::North => f.next = true,
                    Button::LeftTrigger | Button::West => f.prev = true,
                    Button::DPadUp => f.up = true,
                    Button::DPadDown => f.down = true,
                    Button::DPadLeft => f.left = true,
                    Button::DPadRight => f.right = true,
                    Button::South => f.confirm = true,
                    Button::Start => {
                        f.pause = true;
                        f.confirm = true;
                    }
                    Button::Select => f.back = true,
                    _ => {}
                }
            }
        }
        // Stick flicks count as d-pad presses in menus.
        for (slot, &id) in self.pads.iter().enumerate() {
            let Some(gp) = g.gamepads().find(|(gid, _)| usize::from(*gid) == id).map(|(_, gp)| gp) else { continue };
            let s = vec2(gp.value(Axis::LeftStickX), -gp.value(Axis::LeftStickY));
            let p = self.stick_prev[slot];
            let f = &mut self.pad_frame[slot];
            f.up |= s.y < -0.6 && p.y >= -0.6;
            f.down |= s.y > 0.6 && p.y <= 0.6;
            f.left |= s.x < -0.6 && p.x >= -0.6;
            f.right |= s.x > 0.6 && p.x <= 0.6;
            self.stick_prev[slot] = s;
        }
    }

    /// The input for the next simulation tick; presses are consumed.
    pub fn take(&mut self) -> [PlayerInput; 2] {
        let out = self.pending;
        for p in &mut self.pending {
            p.clear_presses();
        }
        out
    }

    /// Forget latched presses (e.g. after leaving a menu).
    pub fn reset(&mut self) {
        self.pending = Default::default();
    }

    /// Menu navigation from any device, for the current frame.
    pub fn menu(&mut self) -> MenuNav {
        let mut n = MenuNav {
            up: is_key_pressed(Up) || is_key_pressed(W),
            down: is_key_pressed(Down) || is_key_pressed(S),
            left: is_key_pressed(Left) || is_key_pressed(A),
            right: is_key_pressed(Right) || is_key_pressed(D),
            confirm: is_key_pressed(Enter) || is_key_pressed(Space) || is_key_pressed(KpEnter),
            back: is_key_pressed(Escape) || is_key_pressed(Backspace),
            pause: is_key_pressed(P) || is_key_pressed(Escape),
        };
        for f in &self.pad_frame {
            n.up |= f.up;
            n.down |= f.down;
            n.left |= f.left;
            n.right |= f.right;
            n.confirm |= f.confirm;
            n.back |= f.back;
            n.pause |= f.pause;
        }
        n
    }
}

impl Default for Inputs {
    fn default() -> Self {
        Self::new()
    }
}
