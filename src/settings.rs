//! Player settings in `settings.txt`, shared by every world.

use crate::save;

pub const HANDHELD: bool = cfg!(feature = "gizlet-os");

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// View distance in columns, 0 = the platform default.
    pub view: i32,
    pub fov: i32,
    pub sensitivity: i32,
    pub invert_y: bool,
    pub bobbing: bool,
    pub auto_sprint: bool,
    pub music: i32,
    pub sound: i32,
    /// `None` follows the system.
    pub english: Option<bool>,
    pub perf: bool,
}

/// The view distance the platform starts with: measured on an R36MAX2 with
/// the benchmark flight (the largest of 3–5 that holds 60 frames per second).
pub fn default_view() -> i32 {
    if let Some(v) = std::env::var("RUSTCRAFT_VIEW").ok().and_then(|v| v.parse().ok()) {
        return v;
    }
    if HANDHELD {
        3
    } else {
        8
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            view: 0,
            fov: if HANDHELD { 70 } else { 75 },
            sensitivity: 5,
            invert_y: false,
            bobbing: true,
            auto_sprint: HANDHELD,
            music: 60,
            sound: 80,
            english: None,
            perf: std::env::var("RUSTCRAFT_PERF").is_ok_and(|v| v == "1"),
        }
    }
}

impl Settings {
    pub fn view_distance(&self) -> i32 {
        if self.view == 0 {
            default_view()
        } else {
            self.view
        }
    }

    pub fn max_view() -> i32 {
        if HANDHELD {
            6
        } else {
            12
        }
    }

    pub fn load() -> Settings {
        let mut s = Settings::default();
        let Ok(text) = std::fs::read_to_string(save::root().join("settings.txt")) else { return s };
        for line in text.lines() {
            let (k, v) = line.split_once(' ').unwrap_or((line, ""));
            let n = v.parse::<i32>().ok();
            let on = v == "1";
            match k {
                "view" => s.view = n.unwrap_or(0).clamp(0, Settings::max_view()),
                "fov" => s.fov = n.unwrap_or(s.fov).clamp(60, 100),
                "sensitivity" => s.sensitivity = n.unwrap_or(5).clamp(1, 10),
                "invert_y" => s.invert_y = on,
                "bobbing" => s.bobbing = on,
                "auto_sprint" => s.auto_sprint = on,
                "music" => s.music = n.unwrap_or(60).clamp(0, 100),
                "sound" => s.sound = n.unwrap_or(80).clamp(0, 100),
                "lang" => s.english = match v {
                    "en" => Some(true),
                    "zh" => Some(false),
                    _ => None,
                },
                "perf" => s.perf = on,
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let text = format!(
            "view {}\nfov {}\nsensitivity {}\ninvert_y {}\nbobbing {}\nauto_sprint {}\nmusic {}\nsound {}\nlang {}\nperf {}\n",
            self.view,
            self.fov,
            self.sensitivity,
            self.invert_y as u8,
            self.bobbing as u8,
            self.auto_sprint as u8,
            self.music,
            self.sound,
            match self.english {
                Some(true) => "en",
                Some(false) => "zh",
                None => "system",
            },
            self.perf as u8
        );
        if let Err(e) = save::write_atomic(&save::root().join("settings.txt"), text.as_bytes()) {
            eprintln!("rustcraft: could not save settings: {e}");
        }
    }
}
