//! Keyboard and gamepad input for one or two local players.
//!
//! Held states (movement, fire) are sampled every frame; presses are latched
//! until the next simulation tick consumes them, so a quick tap between two
//! ticks is never lost.
//!
//! Gamepads: on desktop through gilrs, in the browser through the Gamepad API (`web/gamepad.js`;
//! gilrs would need wasm-bindgen there, which macroquad's JS loader doesn't provide). Both fill the
//! same `PadState`, so everything after that is shared.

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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

/// Gamepad buttons as bits, in the browser's "standard gamepad" order (gilrs buttons are mapped
/// onto the same bits).
mod pad_btn {
    pub const SOUTH: u32 = 1 << 0; // A / Cross
    pub const EAST: u32 = 1 << 1; // B / Circle
    pub const WEST: u32 = 1 << 2; // X / Square
    pub const NORTH: u32 = 1 << 3; // Y / Triangle
    pub const LB: u32 = 1 << 4;
    pub const RB: u32 = 1 << 5;
    pub const LT: u32 = 1 << 6;
    pub const RT: u32 = 1 << 7;
    pub const SELECT: u32 = 1 << 8;
    pub const START: u32 = 1 << 9;
    pub const UP: u32 = 1 << 12;
    pub const DOWN: u32 = 1 << 13;
    pub const LEFT: u32 = 1 << 14;
    pub const RIGHT: u32 = 1 << 15;
}
use pad_btn::*;

/// One gamepad this frame, the same on desktop and in the browser.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PadState {
    id: usize,
    /// Sticks, -1..1, y pointing down (as on screen).
    left: Vec2,
    right: Vec2,
    /// Buttons held down (`pad_btn` bits).
    held: u32,
    /// Buttons pressed since the last frame even if already released again (desktop only: gilrs
    /// reports press events; the browser only has held states).
    pressed: u32,
}

/// Presses for one frame: buttons that went down since `before`, and stick flicks for menus.
fn pad_presses(now: &PadState, before: &PadState) -> PadPresses {
    let p = (now.held & !before.held) | now.pressed;
    let has = |b: u32| p & b != 0;
    let (s, o) = (now.left, before.left);
    PadPresses {
        dash: has(EAST | LT),
        next: has(RB | NORTH),
        prev: has(LB | WEST),
        up: has(UP) || (s.y < -0.6 && o.y >= -0.6),
        down: has(DOWN) || (s.y > 0.6 && o.y <= 0.6),
        left: has(LEFT) || (s.x < -0.6 && o.x >= -0.6),
        right: has(RIGHT) || (s.x > 0.6 && o.x <= 0.6),
        confirm: has(SOUTH | START),
        back: has(EAST | SELECT),
        pause: has(START),
    }
}

pub struct Inputs {
    #[cfg(not(target_arch = "wasm32"))]
    gilrs: Option<Gilrs>,
    pending: [PlayerInput; 2],
    /// Gamepad ids in connection order.
    pads: Vec<usize>,
    pad_frame: Vec<PadPresses>,
    /// This frame's state of each gamepad in `pads`.
    pad_states: Vec<PadState>,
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
            pad_states: Vec::new(),
            swap_pads: false,
        }
    }

    pub fn pad_count(&self) -> usize {
        self.pads.len()
    }

    /// Which player a gamepad slot drives.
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

    fn merge_pads(&self, player: usize, players: usize, now: &mut PlayerInput) {
        for (slot, st) in self.pad_states.iter().enumerate() {
            if self.pad_player(slot, players) != Some(player) {
                continue;
            }
            let held = |b: u32| st.held & b != 0;
            let mut stick = st.left;
            if held(LEFT) {
                stick.x = -1.0;
            }
            if held(RIGHT) {
                stick.x = 1.0;
            }
            if held(UP) {
                stick.y = -1.0;
            }
            if held(DOWN) {
                stick.y = 1.0;
            }
            if stick.length() > 0.25 {
                now.mv = stick.clamp_length_max(1.0);
            }
            if st.right.length() > 0.35 {
                now.aim = st.right.try_normalize();
                if st.right.length() > 0.6 {
                    now.fire = true;
                }
            }
            if held(SOUTH | RT) {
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

    fn poll_pads(&mut self) {
        let mut fresh = self.read_pads();
        fresh.sort_unstable_by_key(|p| p.id);
        let ids: Vec<usize> = fresh.iter().map(|p| p.id).collect();
        if ids != self.pads {
            // a gamepad came or went: start from "nothing held" (no stale presses)
            self.pads = ids;
            self.pad_states = fresh.iter().map(|p| PadState { id: p.id, ..Default::default() }).collect();
        }
        self.pad_frame = fresh.iter().zip(&self.pad_states).map(|(n, b)| pad_presses(n, b)).collect();
        self.pad_states = fresh;
    }

    /// Desktop: gilrs. Its events must be drained every frame anyway to update its state.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_pads(&mut self) -> Vec<PadState> {
        let Some(g) = &mut self.gilrs else { return Vec::new() };
        let mut pressed: Vec<(usize, u32)> = Vec::new();
        while let Some(ev) = g.next_event() {
            if let EventType::ButtonPressed(b, _) = ev.event {
                pressed.push((usize::from(ev.id), gilrs_bit(b)));
            }
        }
        g.gamepads()
            .filter(|(_, gp)| gp.is_connected())
            .map(|(id, gp)| {
                let id = usize::from(id);
                PadState {
                    id,
                    left: vec2(gp.value(Axis::LeftStickX), -gp.value(Axis::LeftStickY)),
                    right: vec2(gp.value(Axis::RightStickX), -gp.value(Axis::RightStickY)),
                    held: GILRS_BUTTONS.iter().filter(|b| gp.is_pressed(**b)).fold(0, |m, b| m | gilrs_bit(*b)),
                    pressed: pressed.iter().filter(|(i, _)| *i == id).fold(0, |m, (_, b)| m | b),
                }
            })
            .collect()
    }

    /// Browser: `ss_gamepads` in `web/gamepad.js` writes 6 floats per gamepad: index, left x/y,
    /// right x/y (y down) and the held buttons as a bit mask.
    #[cfg(target_arch = "wasm32")]
    fn read_pads(&mut self) -> Vec<PadState> {
        #[link(wasm_import_module = "env")]
        unsafe extern "C" {
            fn ss_gamepads(ptr: *mut f32, max: u32) -> u32;
        }
        const MAX: usize = 4;
        let mut buf = [0f32; MAX * 6];
        let n = unsafe { ss_gamepads(buf.as_mut_ptr(), MAX as u32) } as usize;
        buf.chunks(6)
            .take(n.min(MAX))
            .map(|c| PadState { id: c[0] as usize, left: vec2(c[1], c[2]), right: vec2(c[3], c[4]), held: c[5] as u32, pressed: 0 })
            .collect()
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

#[cfg(not(target_arch = "wasm32"))]
const GILRS_BUTTONS: [Button; 14] = [
    Button::South,
    Button::East,
    Button::West,
    Button::North,
    Button::LeftTrigger,
    Button::RightTrigger,
    Button::LeftTrigger2,
    Button::RightTrigger2,
    Button::Select,
    Button::Start,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
];

/// gilrs calls the bumpers LeftTrigger/RightTrigger and the triggers LeftTrigger2/RightTrigger2.
#[cfg(not(target_arch = "wasm32"))]
fn gilrs_bit(b: Button) -> u32 {
    match b {
        Button::South => SOUTH,
        Button::East => EAST,
        Button::West => WEST,
        Button::North => NORTH,
        Button::LeftTrigger => LB,
        Button::RightTrigger => RB,
        Button::LeftTrigger2 => LT,
        Button::RightTrigger2 => RT,
        Button::Select => SELECT,
        Button::Start => START,
        Button::DPadUp => UP,
        Button::DPadDown => DOWN,
        Button::DPadLeft => LEFT,
        Button::DPadRight => RIGHT,
        _ => 0,
    }
}

impl Default for Inputs {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(held: u32, left: Vec2) -> PadState {
        PadState { id: 0, left, right: Vec2::ZERO, held, pressed: 0 }
    }

    #[test]
    fn a_held_button_presses_once() {
        let none = pad(0, Vec2::ZERO);
        let a = pad(SOUTH, Vec2::ZERO);
        assert!(pad_presses(&a, &none).confirm, "pressed");
        assert!(!pad_presses(&a, &a).confirm, "still held: no new press");
    }

    #[test]
    fn a_tap_between_two_frames_still_counts() {
        // desktop: gilrs reported the press, but the button is already up again
        let tapped = PadState { pressed: RB, ..pad(0, Vec2::ZERO) };
        assert!(pad_presses(&tapped, &pad(0, Vec2::ZERO)).next);
    }

    #[test]
    fn buttons_map_to_actions() {
        let none = pad(0, Vec2::ZERO);
        let p = |b| pad_presses(&pad(b, Vec2::ZERO), &none);
        assert_eq!(p(START), PadPresses { pause: true, confirm: true, ..Default::default() });
        assert_eq!(p(EAST), PadPresses { dash: true, back: true, ..Default::default() });
        assert_eq!(p(LT), PadPresses { dash: true, ..Default::default() });
        assert_eq!(p(LB), PadPresses { prev: true, ..Default::default() });
        assert_eq!(p(RB), PadPresses { next: true, ..Default::default() });
        assert_eq!(p(SELECT), PadPresses { back: true, ..Default::default() });
    }

    #[test]
    fn a_stick_flick_navigates_menus_once() {
        let rest = pad(0, Vec2::ZERO);
        let down = pad(0, vec2(0.0, 0.9));
        assert!(pad_presses(&down, &rest).down);
        assert!(!pad_presses(&down, &down).down, "holding the stick doesn't repeat");
        assert!(pad_presses(&pad(0, vec2(-0.9, 0.0)), &rest).left);
    }
}
