//! Gizcraft: an original block survival sandbox for Gizlet handhelds, macOS
//! and Windows, in Rust + raylib. This first commit only opens the window and
//! shows the title while the game is being built.

use raylib_sys::{self as ffi, ConfigFlags as F};
use rayui::paint::Painter;
use rayui::platform::fonts::{Fonts, Weight};
use rayui::theme::Theme;

/// Without a window system: raylib's DRM platform on the whole panel.
const KMS: bool = cfg!(feature = "gizlet-os");

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("gizcraft {version}");
        return;
    }
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS {
        flags |= F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    unsafe {
        ffi::SetTraceLogLevel(ffi::TraceLogLevel::LOG_WARNING as i32);
        ffi::SetConfigFlags(flags);
        let (w, h) = if KMS { (0, 0) } else { (960, 720) };
        ffi::InitWindow(w, h, c"Gizcraft".as_ptr());
        if !ffi::IsWindowReady() {
            eprintln!("gizcraft: the display could not be opened");
            std::process::exit(1);
        }
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
    }
    let title = "Gizcraft";
    let note = "正在建造中 · Under construction";
    let mut painter = Painter::new(Fonts::new([title, note]), Theme::dark());
    let seconds: Option<f64> = std::env::var("GIZCRAFT_SECONDS").ok().and_then(|v| v.parse().ok());
    while !unsafe { ffi::WindowShouldClose() } {
        if seconds.is_some_and(|s| unsafe { ffi::GetTime() } >= s) {
            break;
        }
        painter.resize();
        painter.begin_frame();
        unsafe { ffi::BeginDrawing() };
        painter.gradient_v(0.0, 0.0, painter.w, painter.h, color(0x93CBEA), color(0xD5EBF6));
        painter.text_center(title, painter.w / 2.0, painter.h * 0.42, 96.0, Weight::Bold, color(0x0F2F48));
        painter.text_center(note, painter.w / 2.0, painter.h * 0.58, 28.0, Weight::Regular, color(0x0F2F48));
        unsafe { ffi::EndDrawing() };
    }
    drop(painter);
    unsafe { ffi::CloseWindow() };
}

fn color(rgb: u32) -> ffi::Color {
    ffi::Color { r: (rgb >> 16) as u8, g: (rgb >> 8) as u8, b: rgb as u8, a: 255 }
}
