//! Every control comes from gizlet-device-input: the keyboard, controllers and,
//! on Gizlet OS, the handheld's own devices, through the player's mapping
//! (`GIZLET_INPUT_CONFIG`), the defaults and the A/B setting. The mouse is not
//! used.
//!
//! Default keys: arrows or WASD are the D-pad, which walks forward and back and
//! turns; R and F tilt the view (the right stick); Space, Enter or K is A;
//! Backspace or J is B; I is X; U is Y; Q and E are L1 and R1; Z and C are L2
//! and R2; P is Start; O is Select.

use gizlet_device_input::{self as device, Frame, InputConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L2,
    R2,
    Select,
    Start,
    L3,
    R3,
}

pub const BUTTONS: usize = device::BUTTONS;
const DIRS: [Button; 4] = [Button::Up, Button::Down, Button::Left, Button::Right];
const STEER: f32 = 0.6;

fn repeat(held: f32, down: bool, dt: f32) -> (f32, bool) {
    const FIRST: f32 = 0.36;
    const EVERY: f32 = 0.09;
    if !down {
        return (0.0, false);
    }
    let now = held + dt;
    let fires = held >= FIRST && ((held - FIRST) / EVERY).floor() != ((now - FIRST) / EVERY).floor();
    (now, fires)
}

pub struct Controls {
    /// None for `idle`.
    input: Option<device::Input>,
    cur: [bool; BUTTONS],
    prev: [bool; BUTTONS],
    taps: [bool; BUTTONS],
    held_time: [f32; BUTTONS],
    held: [f32; 4],
    repeat: [bool; 4],
    /// The D-pad itself, without the left stick steering it (for menus).
    dpad: [bool; 4],
    pub left: (f32, f32),
    pub right: (f32, f32),
    swap_ab: bool,
    keyboard_is_gamepad: bool,
    /// Some input arrived this frame.
    pub active: bool,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_mtime: Option<std::time::SystemTime>,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_checked: f64,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_scan_time: f64,
}

impl Controls {
    /// Controls with nothing pressed and no devices, for the game to step
    /// the player while a screen takes the buttons.
    pub fn idle() -> Controls {
        Controls::with(None, false)
    }

    pub fn new() -> Controls {
        let swap = std::env::var("GIZLET_SWAP_AB").is_ok_and(|v| v == "1");
        let mut config = InputConfig::load_mapping();
        config.swap_ab(swap);
        let swap_ab = swap && !config.from_file;
        Controls::with(Some(device::Input::new(config)), swap_ab)
    }

    fn with(input: Option<device::Input>, swap_ab: bool) -> Controls {
        Controls {
            input,
            cur: [false; BUTTONS],
            prev: [false; BUTTONS],
            taps: [false; BUTTONS],
            held_time: [0.0; BUTTONS],
            held: [0.0; 4],
            repeat: [false; 4],
            dpad: [false; 4],
            left: (0.0, 0.0),
            right: (0.0, 0.0),
            swap_ab,
            keyboard_is_gamepad: false,
            active: false,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_mtime: None,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_checked: -10.0,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_scan_time: 0.0,
        }
    }

    #[cfg(target_os = "emscripten")]
    pub fn poll_browser(&mut self, dt: f32, time: f64) {
        let Some(input) = &mut self.input else { return };
        let frame = input.read(time);
        self.update(&frame, dt);
    }

    #[cfg(not(target_os = "emscripten"))]
    pub fn poll(&mut self, dt: f32, time: f64) {
        #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
        let read_time = {
            if time - self.evdev_checked >= 2.0 {
                self.evdev_checked = time;
                let mtime = std::fs::metadata("/dev/input").and_then(|m| m.modified()).ok();
                if self.evdev_mtime.is_none() {
                    self.evdev_mtime = mtime;
                } else if mtime != self.evdev_mtime {
                    self.evdev_mtime = mtime;
                    self.evdev_scan_time += 3.0;
                }
            }
            self.evdev_scan_time
        };
        #[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
        let read_time = time;
        let Some(input) = &mut self.input else { return };
        let frame = input.read(read_time);
        self.update(&frame, dt);
    }

    /// Replays a scripted frame (tests and the benchmark flight).
    pub fn inject(&mut self, buttons: [bool; BUTTONS], left: (f32, f32), right: (f32, f32), dt: f32) {
        self.prev = self.cur;
        self.cur = buttons;
        self.taps = [false; BUTTONS];
        self.dpad = DIRS.map(|d| buttons[d as usize]);
        self.left = left;
        self.right = right;
        for i in 0..BUTTONS {
            self.held_time[i] = if self.cur[i] { self.held_time[i] + dt } else { 0.0 };
        }
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    fn update(&mut self, frame: &Frame, dt: f32) {
        let mut buttons = frame.mapped.buttons;
        self.dpad = DIRS.map(|d| buttons[d as usize]);
        self.left = frame.mapped.sticks[0];
        self.right = frame.mapped.sticks[1];
        let steer = STEER.max(self.input.as_ref().map_or(0.0, |i| i.config.deadzone[0]));
        let raw = frame.mapped.raw[0];
        let mut menu = buttons;
        for (b, on) in [
            (Button::Up, raw.1 < -steer),
            (Button::Down, raw.1 > steer),
            (Button::Left, raw.0 < -steer),
            (Button::Right, raw.0 > steer),
        ] {
            menu[b as usize] |= on;
        }
        buttons = menu;
        self.prev = self.cur;
        self.cur = buttons;
        self.taps = frame.presses;
        self.keyboard_is_gamepad = frame.keyboard_is_gamepad;
        self.active = buttons.iter().any(|b| *b) || self.left != (0.0, 0.0) || self.right != (0.0, 0.0);
        for i in 0..BUTTONS {
            self.held_time[i] = if self.cur[i] { self.held_time[i] + dt } else { 0.0 };
        }
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    pub fn down(&self, b: Button) -> bool {
        self.cur[b as usize]
    }

    pub fn pressed(&self, b: Button) -> bool {
        (self.cur[b as usize] && !self.prev[b as usize]) || self.taps[b as usize]
    }

    pub fn released(&self, b: Button) -> bool {
        !self.cur[b as usize] && self.prev[b as usize]
    }

    pub fn keyboard_is_gamepad(&self) -> bool {
        self.keyboard_is_gamepad
    }

    pub fn held_for(&self, b: Button) -> f32 {
        self.held_time[b as usize]
    }

    /// Pressed, or repeating while held: for menu directions.
    pub fn nav(&self, b: Button) -> bool {
        self.pressed(b) || DIRS.iter().position(|d| *d == b).is_some_and(|i| self.repeat[i])
    }

    /// Walking: the left stick when pushed (x strafes, y is back), else the
    /// D-pad's up and down (WASD or the arrows on a keyboard).
    pub fn movement(&self) -> (f32, f32) {
        if self.left != (0.0, 0.0) {
            return self.left;
        }
        let y = self.dpad[1] as i32 - self.dpad[0] as i32;
        (0.0, y as f32)
    }

    /// Turning with the D-pad: -1 left, 1 right.
    pub fn turn(&self) -> f32 {
        (self.dpad[3] as i32 - self.dpad[2] as i32) as f32
    }

    /// How long the D-pad has been held left or right.
    pub fn turn_held(&self) -> f32 {
        if self.dpad[2] {
            self.held_for(Button::Left)
        } else if self.dpad[3] {
            self.held_for(Button::Right)
        } else {
            0.0
        }
    }

    pub fn mine(&self) -> bool {
        self.down(Button::R2)
    }
    pub fn mine_pressed(&self) -> bool {
        self.pressed(Button::R2)
    }
    pub fn use_down(&self) -> bool {
        self.down(Button::L2)
    }
    pub fn use_pressed(&self) -> bool {
        self.pressed(Button::L2)
    }
    pub fn use_released(&self) -> bool {
        self.released(Button::L2)
    }

    /// The label for a button after the A/B swap.
    pub fn label(&self, b: Button) -> &'static str {
        match (b, self.swap_ab) {
            (Button::A, false) | (Button::B, true) => "A",
            (Button::A, true) | (Button::B, false) => "B",
            (Button::X, _) => "X",
            (Button::Y, _) => "Y",
            (Button::L1, _) => "L1",
            (Button::R1, _) => "R1",
            (Button::L2, _) => "L2",
            (Button::R2, _) => "R2",
            (Button::Start, _) => "Start",
            (Button::Select, _) => "Select",
            _ => "",
        }
    }
}
