//! The Gizlet buttons from gizlet-device-input: the keyboard, controllers and,
//! on Gizlet OS, the handheld's own devices, through the player's mapping
//! (`GIZLET_INPUT_CONFIG`), the defaults and the A/B setting. On a desktop the
//! mouse also looks around and clicks (left mines, right places, the wheel
//! changes the hotbar slot, the middle button switches the view).
//!
//! Default keys: arrows or WASD move; Space, Enter or K is A; Backspace or J is
//! B; I is X; U is Y; Q and E are L1 and R1; Z and C are L2 and R2; P is Start;
//! O is Select.

use gizlet_device_input::{self as device, Frame, InputConfig};
use raylib_sys as ffi;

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
    input: device::Input,
    cur: [bool; BUTTONS],
    prev: [bool; BUTTONS],
    taps: [bool; BUTTONS],
    held_time: [f32; BUTTONS],
    held: [f32; 4],
    repeat: [bool; 4],
    pub left: (f32, f32),
    pub right: (f32, f32),
    /// Mouse movement this frame, in pixels, while the pointer is captured.
    pub mouse: (f32, f32),
    pub wheel: f32,
    pub mouse_left: bool,
    pub mouse_right: bool,
    mouse_left_prev: bool,
    mouse_right_prev: bool,
    pub mouse_middle_pressed: bool,
    /// The pointer is held by the game (desktop, while playing).
    pub captured: bool,
    swap_ab: bool,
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
    pub fn new() -> Controls {
        let swap = std::env::var("GIZLET_SWAP_AB").is_ok_and(|v| v == "1");
        let mut config = InputConfig::load_mapping();
        config.swap_ab(swap);
        let swap_ab = swap && !config.from_file;
        Controls {
            input: device::Input::new(config),
            cur: [false; BUTTONS],
            prev: [false; BUTTONS],
            taps: [false; BUTTONS],
            held_time: [0.0; BUTTONS],
            held: [0.0; 4],
            repeat: [false; 4],
            left: (0.0, 0.0),
            right: (0.0, 0.0),
            mouse: (0.0, 0.0),
            wheel: 0.0,
            mouse_left: false,
            mouse_right: false,
            mouse_left_prev: false,
            mouse_right_prev: false,
            mouse_middle_pressed: false,
            captured: false,
            swap_ab,
            active: false,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_mtime: None,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_checked: -10.0,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_scan_time: 0.0,
        }
    }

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
        let frame = self.input.read(read_time, false);
        self.update(&frame, dt);
        self.read_mouse();
    }

    /// Replays a scripted frame (tests and the benchmark flight).
    pub fn inject(&mut self, buttons: [bool; BUTTONS], left: (f32, f32), right: (f32, f32), dt: f32) {
        self.prev = self.cur;
        self.cur = buttons;
        self.taps = [false; BUTTONS];
        self.left = left;
        self.right = right;
        self.mouse = (0.0, 0.0);
        self.wheel = 0.0;
        self.mouse_left = false;
        self.mouse_right = false;
        self.mouse_middle_pressed = false;
        for i in 0..BUTTONS {
            self.held_time[i] = if self.cur[i] { self.held_time[i] + dt } else { 0.0 };
        }
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    fn update(&mut self, frame: &Frame, dt: f32) {
        let mut buttons = frame.mapped.buttons;
        self.left = frame.mapped.sticks[0];
        self.right = frame.mapped.sticks[1];
        let steer = STEER.max(self.input.config.deadzone[0]);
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
        self.active = buttons.iter().any(|b| *b) || self.left != (0.0, 0.0) || self.right != (0.0, 0.0);
        for i in 0..BUTTONS {
            self.held_time[i] = if self.cur[i] { self.held_time[i] + dt } else { 0.0 };
        }
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    fn read_mouse(&mut self) {
        if cfg!(feature = "gizlet-os") {
            return;
        }
        unsafe {
            let d = ffi::GetMouseDelta();
            self.mouse = if self.captured { (d.x, d.y) } else { (0.0, 0.0) };
            self.wheel = ffi::GetMouseWheelMove();
            self.mouse_left_prev = self.mouse_left;
            self.mouse_right_prev = self.mouse_right;
            self.mouse_left = ffi::IsMouseButtonDown(ffi::MouseButton::MOUSE_BUTTON_LEFT as i32);
            self.mouse_right = ffi::IsMouseButtonDown(ffi::MouseButton::MOUSE_BUTTON_RIGHT as i32);
            self.mouse_middle_pressed = ffi::IsMouseButtonPressed(ffi::MouseButton::MOUSE_BUTTON_MIDDLE as i32);
        }
        if self.mouse != (0.0, 0.0) || self.mouse_left || self.mouse_right {
            self.active = true;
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

    pub fn held_for(&self, b: Button) -> f32 {
        self.held_time[b as usize]
    }

    /// Pressed, or repeating while held: for menu directions.
    pub fn nav(&self, b: Button) -> bool {
        self.pressed(b) || DIRS.iter().position(|d| *d == b).is_some_and(|i| self.repeat[i])
    }

    /// The left stick when pushed, else the D-pad (which is WASD on a keyboard).
    pub fn movement(&self) -> (f32, f32) {
        if self.left != (0.0, 0.0) {
            return self.left;
        }
        let mut x = 0.0;
        let mut y = 0.0;
        if self.down(Button::Left) {
            x -= 1.0;
        }
        if self.down(Button::Right) {
            x += 1.0;
        }
        if self.down(Button::Up) {
            y -= 1.0;
        }
        if self.down(Button::Down) {
            y += 1.0;
        }
        let l = f32::hypot(x, y);
        if l > 0.0 {
            (x / l, y / l)
        } else {
            (0.0, 0.0)
        }
    }

    pub fn mine(&self) -> bool {
        self.down(Button::R2) || self.mouse_left
    }
    pub fn mine_pressed(&self) -> bool {
        self.pressed(Button::R2) || (self.mouse_left && !self.mouse_left_prev)
    }
    pub fn use_down(&self) -> bool {
        self.down(Button::L2) || self.mouse_right
    }
    pub fn use_pressed(&self) -> bool {
        self.pressed(Button::L2) || (self.mouse_right && !self.mouse_right_prev)
    }
    pub fn use_released(&self) -> bool {
        self.released(Button::L2) || (!self.mouse_right && self.mouse_right_prev)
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
