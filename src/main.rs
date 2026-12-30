//! Rustcraft: an original block survival sandbox for Gizlet handhelds, macOS
//! and Windows, in Rust + raylib.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: where worlds and settings are kept.
//! - `GIZLET_LANG`: `en` for English, `zh` for Chinese (the system's otherwise).
//! - `GIZLET_INPUT_CONFIG`, `GIZLET_SWAP_AB=1`: the player's controls.
//! - `RUSTCRAFT_WINDOW=WxH`: the desktop window size.
//! - `RUSTCRAFT_VIEW=N`: the default view distance in columns.
//! - `RUSTCRAFT_SCALE=K`: the 3D resolution relative to the screen (0.4375 on
//!   the handheld, a 448×336 target on its 4:3 panels; 1 on a desktop).
//! - `RUSTCRAFT_PERF=1`: start with the performance panel.
//! - `RUSTCRAFT_SECONDS=N`: quit after N seconds.
//! - `RUSTCRAFT_BENCH=1`: the benchmark flight: a fixed seed and route for
//!   three minutes, then frame times, draw calls and triangles are printed.
//! - `RUSTCRAFT_CAPTURE=FILE.png`: render one picture and exit, with
//!   `RUSTCRAFT_SCENE` (`title`, `world`, `hud`, `inspect`, `inventory`, `cover`, `night`, `animals`, `ride`, `saddle`),
//!   `RUSTCRAFT_SEED`, `RUSTCRAFT_POS=x,y,z`, `RUSTCRAFT_LOOK=yaw,pitch`,
//!   `RUSTCRAFT_PHASE` (0–1 through the day) and `RUSTCRAFT_SIZE=WxH`.

mod app;
mod art;
mod audio;
mod content;
mod game;
mod gen;
mod hud;
mod input;
mod inv;
mod invui;
mod jobs;
mod math;
mod mesh;
mod mobs;
mod play;
mod player;
mod render;
mod save;
mod settings;
#[cfg(test)]
mod tests;
mod text;
mod view;
mod world;
#[cfg(target_os = "emscripten")]
mod browser;

use app::{App, Screen};
use raylib_sys::{self as ffi, ConfigFlags as F};
use rayui::paint::Painter;
use rayui::platform::fonts::Fonts;
use rayui::theme::Theme;
use std::sync::atomic::{AtomicBool, Ordering};

/// Without a window system: raylib's DRM platform on the whole panel.
const KMS: bool = cfg!(feature = "gizlet-os");

static TERM: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn on_term(_: libc::c_int) {
    TERM.store(true, Ordering::SeqCst);
}

#[cfg(all(target_os = "macos", not(feature = "gizlet-os")))]
unsafe extern "C" {
    fn glfwInitHint(hint: i32, value: i32);
}

fn env_num<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok().and_then(|v| v.parse().ok())
}

fn env_pair(name: &str) -> Option<(f32, f32)> {
    let v = std::env::var(name).ok()?;
    let (a, b) = v.split_once(|c| c == 'x' || c == ',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// Points rayui at Gizlet Sans. Gizlet OS names the Runtime's font folder in
/// `GIZLET_FONT_DIR`; elsewhere the desktop packages carry the same fonts in
/// `fonts/` beside `bin/`, and a source checkout has them in `assets/fonts`.
fn find_fonts() {
    let has = |d: &std::path::Path| d.join("GizletSans-Regular.ttf").is_file() && d.join("GizletSans-Bold.ttf").is_file();
    if std::env::var_os("GIZLET_FONT_DIR").is_some_and(|d| has(std::path::Path::new(&d))) {
        return;
    }
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    let candidates = [
        exe_dir.map(|d| d.join("..").join("fonts")),
        Some(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join("fonts")),
    ];
    for dir in candidates.into_iter().flatten() {
        if has(&dir) {
            std::env::set_var("GIZLET_FONT_DIR", dir);
            return;
        }
    }
}

/// Reads `RUSTCRAFT_*` settings from `dev.env` in the save folder: on the
/// handheld the launcher starts the game without a shell to set them in.
fn dev_env() {
    let Ok(text) = std::fs::read_to_string(save::root().join("dev.env")) else { return };
    for line in text.lines() {
        if let Some((k, v)) = line.trim().split_once('=') {
            if k.starts_with("RUSTCRAFT_") {
                std::env::set_var(k, v);
            }
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("rustcraft {version}");
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--spawn") {
        let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(20261209);
        let (x, y, z) = game::spawn_point(seed);
        println!("{x} {y} {z}");
        return;
    }
    #[cfg(target_os = "emscripten")]
    {
        std::env::set_var("GIZLET_FONT_DIR", "/fonts");
        if let Err(error) = save::restore_browser() {
            browser::startup_error(&format!("Could not open browser saves: {error}"));
            return;
        }
    }
    #[cfg(not(target_os = "emscripten"))]
    {
        dev_env();
        find_fonts();
    }
    #[cfg(all(unix, not(target_os = "emscripten")))]
    unsafe {
        libc::signal(libc::SIGTERM, on_term as *const () as usize);
    }
    let capture = std::env::var("RUSTCRAFT_CAPTURE").ok();
    let bench = std::env::var("RUSTCRAFT_BENCH").is_ok_and(|v| v == "1");
    let size = env_pair("RUSTCRAFT_SIZE").or(env_pair("RUSTCRAFT_WINDOW"));
    let mut flags = 0u32;
    if capture.is_none() {
        flags |= F::FLAG_VSYNC_HINT as u32;
    }
    if !KMS && !cfg!(target_os = "emscripten") {
        flags |= F::FLAG_WINDOW_RESIZABLE as u32;
        if capture.is_none() {
            flags |= F::FLAG_WINDOW_HIGHDPI as u32;
        }
    }
    let hidden = capture.is_some() || std::env::var("RUSTCRAFT_HIDDEN").is_ok_and(|v| v == "1");
    if hidden {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
        // Never become the frontmost app (no Dock icon, no focus) while capturing.
        #[cfg(all(target_os = "macos", not(feature = "gizlet-os")))]
        unsafe {
            glfwInitHint(0x0005_1002, 0);
        }
    }
    unsafe {
        ffi::SetTraceLogLevel(if KMS { ffi::TraceLogLevel::LOG_INFO } else { ffi::TraceLogLevel::LOG_WARNING } as i32);
        ffi::SetConfigFlags(flags);
        #[cfg(target_os = "emscripten")]
        let (w, h) = browser::viewport();
        #[cfg(not(target_os = "emscripten"))]
        let (w, h) = if KMS { (0, 0) } else { size.map_or((960, 720), |(w, h)| (w as i32, h as i32)) };
        ffi::InitWindow(w, h, c"Rustcraft".as_ptr());
        if !ffi::IsWindowReady() || ffi::rlGetShaderIdDefault() == 0 {
            eprintln!("rustcraft: the display could not be opened");
            std::process::exit(1);
        }
        if !KMS && !cfg!(target_os = "emscripten") && size.is_none() && capture.is_none() {
            let m = ffi::GetCurrentMonitor();
            let (mw, mh) = (ffi::GetMonitorWidth(m), ffi::GetMonitorHeight(m));
            let k = ((mw as f32 * 0.8) / 960.0).min((mh as f32 * 0.8) / 720.0).max(0.6);
            let (ww, wh) = ((960.0 * k) as i32, (720.0 * k) as i32);
            ffi::SetWindowSize(ww, wh);
            ffi::SetWindowPosition((mw - ww) / 2, ((mh - wh) / 2).max(30));
            ffi::SetWindowMinSize(480, 360);
        }
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(if capture.is_some() || cfg!(target_os = "emscripten") { 0 } else { 60 });
    }
    // raylib's one batch buffer is rewritten at every flush; on Panfrost that
    // stalls the CPU. Buffers in rotation keep each flush on a fresh one.
    // WebGL uses raylib's default batch. raylib 6 binds an invalid optional
    // normal attribute while initializing additional batches on this backend.
    #[cfg(not(target_os = "emscripten"))]
    let batch = unsafe {
        let mut batch = Box::new(rayui::paint::load_render_batch(24, 4096));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        batch
    };

    let mut seed_text: Vec<&str> = vec![include_str!("text.rs"), include_str!("content.rs"), include_str!("mobs.rs")];
    seed_text.push("←→ ×°%");
    let fonts = Fonts::new(seed_text);
    let mut painter = Painter::new(fonts, Theme::dark());
    hud::prewarm_targets(&mut painter);
    let audio = audio::Audio::new(capture.is_none() && !bench && std::env::var("RUSTCRAFT_MUTE").map_or(true, |v| v != "1"));
    #[cfg(target_os = "emscripten")]
    let workers = 1;
    #[cfg(not(target_os = "emscripten"))]
    let workers = env_num("RUSTCRAFT_THREADS").unwrap_or_else(|| std::thread::available_parallelism().map_or(3, |n| n.get().saturating_sub(1).clamp(1, 3)));
    let mut app = App::new(painter, audio, workers);
    app.apply_settings_public();

    // The handheld draws 3D at a lower resolution and scales it up.
    let scale: f32 = env_num("RUSTCRAFT_SCALE").unwrap_or(if KMS { 0.4375 } else { 1.0 });
    #[cfg(target_os = "emscripten")]
    browser::run(app, scale);
    #[cfg(not(target_os = "emscripten"))]
    native_loop(app, batch, scale, capture, bench);
}

#[cfg(not(target_os = "emscripten"))]
fn native_loop(mut app: App, batch: Box<ffi::rlRenderBatch>, scale: f32, capture: Option<String>, bench: bool) {
    let mut target = None;

    if let Some(path) = &capture {
        run_capture(&mut app, path, scale);
        drop(app);
        unsafe {
            ffi::rlSetRenderBatchActive(std::ptr::null_mut());
            ffi::rlUnloadRenderBatch(*batch);
            ffi::CloseWindow();
        }
        return;
    }
    let mut bench_state = if bench { Some(Bench::start(&mut app)) } else { None };
    let quit_after: Option<f64> = env_num("RUSTCRAFT_SECONDS");
    let mut last = std::time::Instant::now();
    loop {
        if unsafe { ffi::WindowShouldClose() } || app.quit || TERM.load(Ordering::SeqCst) {
            break;
        }
        let now = std::time::Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        app.fps = app.fps * 0.95 + (1.0 / dt.max(0.001)) * 0.05;
        if quit_after.is_some_and(|s| unsafe { ffi::GetTime() } >= s) {
            break;
        }
        let work = std::time::Instant::now();
        let time = unsafe { ffi::GetTime() };
        app.controls.poll(dt, time);
        if let Some(b) = &mut bench_state {
            if b.step(&mut app, dt) {
                break;
            }
        } else {
            app.update(dt);
        }
        draw_frame(&mut app, &mut target, scale, None);
        app.frame_ms = app.frame_ms * 0.9 + work.elapsed().as_secs_f32() * 1000.0 * 0.1;
        if let Some(b) = &mut bench_state {
            b.record(&app, work.elapsed().as_secs_f32() * 1000.0, dt * 1000.0);
        }
    }
    if let Some(b) = bench_state {
        b.report();
    }
    app.save_now();
    if let Some((t, _, _)) = target.take() {
        unsafe { ffi::UnloadRenderTexture(t) };
    }
    drop(app);
    unsafe {
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch);
        ffi::CloseWindow();
    }
}

fn draw_frame(app: &mut App, target: &mut Option<(ffi::RenderTexture2D, i32, i32)>, scale: f32, shot: Option<&str>) {
    let (sw, sh) = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
    let time = app.time;
    let settings = app.settings.clone();
    let mut aim = play::Aim::Nothing;
    // Offscreen 3D first, before the frame begins (one clean pass on Panfrost).
    let offscreen = scale < 0.999;
    if offscreen {
        let (tw, th) = (((sw as f32 * scale) as i32 / 16 * 16).max(64), ((sh as f32 * scale) as i32 / 16 * 16).max(48));
        if target.as_ref().is_none_or(|t| t.1 != tw || t.2 != th) {
            if let Some((t, _, _)) = target.take() {
                unsafe { ffi::UnloadRenderTexture(t) };
            }
            let t = unsafe { ffi::LoadRenderTexture(tw, th) };
            *target = Some((t, tw, th));
        }
        if let Some(g) = app.world_on_screen() {
            let (t, tw, th) = *target.as_ref().unwrap();
            unsafe {
                ffi::BeginTextureMode(t);
                ffi::ClearBackground(ffi::Color { r: 0, g: 0, b: 0, a: 255 });
            }
            if let Some(r) = &mut g.renderer {
                r.upload(g.player.eye(), 2);
            }
            aim = view::draw(g, &settings, time, tw as f32, th as f32);
            unsafe { ffi::EndTextureMode() };
        }
    } else if let Some(g) = app.world_on_screen() {
        if let Some(r) = &mut g.renderer {
            r.upload(g.player.eye(), 4);
        }
    }
    if app.painter.resize() {
        hud::prewarm_targets(&mut app.painter);
    }
    app.painter.begin_frame();
    app.painter.time = time as f64;
    unsafe {
        ffi::BeginDrawing();
        ffi::ClearBackground(ffi::Color { r: 14, g: 12, b: 24, a: 255 });
    }
    let has_world = app.world_on_screen().is_some();
    if has_world {
        if offscreen {
            if let Some((t, tw, th)) = target {
                unsafe {
                    ffi::rlDisableColorBlend();
                    ffi::DrawTexturePro(
                        t.texture,
                        ffi::Rectangle { x: 0.0, y: 0.0, width: *tw as f32, height: -(*th as f32) },
                        ffi::Rectangle { x: 0.0, y: 0.0, width: sw as f32, height: sh as f32 },
                        ffi::Vector2 { x: 0.0, y: 0.0 },
                        0.0,
                        ffi::Color { r: 255, g: 255, b: 255, a: 255 },
                    );
                    ffi::rlDrawRenderBatchActive();
                    ffi::rlEnableColorBlend();
                }
            }
        } else if let Some(g) = app.world_on_screen() {
            aim = view::draw(g, &settings, time, sw as f32, sh as f32);
        }
    }
    app.draw_ui(aim);
    // A capture reads this frame before it is swapped away.
    if let Some(path) = shot {
        unsafe {
            ffi::rlDrawRenderBatchActive();
            let image = ffi::LoadImageFromScreen();
            if let Ok(c) = std::ffi::CString::new(path) {
                ffi::ExportImage(image, c.as_ptr());
            }
            ffi::UnloadImage(image);
        }
    }
    unsafe { ffi::EndDrawing() };
}

/// Renders one picture for the Store or a check, then returns.
fn run_capture(app: &mut App, path: &str, scale: f32) {
    let scene = std::env::var("RUSTCRAFT_SCENE").unwrap_or_else(|_| "world".into());
    let seed: u64 = env_num("RUSTCRAFT_SEED").unwrap_or(20261209);
    let spawn = game::spawn_point(seed);
    let pos = std::env::var("RUSTCRAFT_POS").ok().and_then(|v| {
        let p: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        (p.len() == 3).then(|| math::v3(p[0], p[1], p[2]))
    });
    let look = env_pair("RUSTCRAFT_LOOK");
    let phase: f64 = env_num("RUSTCRAFT_PHASE").unwrap_or(if scene == "night" { 0.8 } else { 0.25 });
    let dir = std::env::temp_dir().join(format!("rustcraft-capture-{}", std::process::id()));
    let info = save::WorldInfo {
        dir: dir.clone(),
        name: "Capture".into(),
        seed,
        gen: 1,
        mode: if matches!(scene.as_str(), "world" | "cover" | "night" | "creative") { save::Mode::Creative } else { save::Mode::Survival },
        difficulty: 0,
        time: phase * game::DAY,
        spawn,
        played: 1.0,
        look: env_num("RUSTCRAFT_LOOK_PRESET").unwrap_or(0),
        saved_at: 0,
    };
    if matches!(scene.as_str(), "title" | "worlds" | "new" | "keyboard") {
        app.setup_menu_capture(&scene);
    } else {
        let radius = app.settings.view_distance();
        let mut g = game::Game::new(info, false, radius, app.workers, true);
        if let Some(p) = pos {
            g.player.body.pos = p;
        }
        if let Some((yaw, pitch)) = look {
            g.player.yaw = yaw;
            g.player.pitch = pitch;
        }
        g.player.flying = true;
        app.game = Some(g);
        app.screen = Screen::Playing;
        app.setup_capture(&scene);
    }
    let mut target = None;
    // Wait for the world, then a few frames for uploads and fonts.
    let start = std::time::Instant::now();
    let mut settled = 0;
    while start.elapsed().as_secs() < 60 {
        app.capture_step(1.0 / 60.0);
        draw_frame(app, &mut target, scale, None);
        let ready = app.world_on_screen().is_none_or(|g| {
            let (d, a) = g.progress(g.radius);
            d >= a
        });
        if ready {
            settled += 1;
            if settled > 30 {
                break;
            }
        }
    }
    app.capture_finish(&scene);
    draw_frame(app, &mut target, scale, Some(path));
    if let Some((t, _, _)) = target {
        unsafe { ffi::UnloadRenderTexture(t) };
    }
    app.game = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// The benchmark flight: fixed seed, fixed route, three minutes.
struct Bench {
    frames: Vec<(f32, f32, u32, u32)>,
    t: f32,
    started: bool,
}

impl Bench {
    fn start(app: &mut App) -> Bench {
        let seed = 42;
        let spawn = game::spawn_point(seed);
        let info = save::WorldInfo {
            dir: std::env::temp_dir().join("rustcraft-bench"),
            name: "Bench".into(),
            seed,
            gen: 1,
            mode: save::Mode::Creative,
            difficulty: 0,
            time: game::DAY * 0.25,
            spawn,
            played: 1.0,
            look: 0,
            saved_at: 0,
        };
        let radius = app.settings.view_distance();
        let mut g = game::Game::new(info, true, radius, app.workers, true);
        g.player.body.pos = math::v3(spawn.0 as f32, 90.0, spawn.2 as f32);
        g.player.flying = true;
        app.game = Some(g);
        app.screen = Screen::Playing;
        Bench { frames: Vec::new(), t: 0.0, started: false }
    }

    /// Flies the route. True when done.
    fn step(&mut self, app: &mut App, dt: f32) -> bool {
        let Some(g) = &mut app.game else { return true };
        g.stream();
        if !self.started {
            let (d, a) = g.progress(g.radius);
            if d < a {
                return false;
            }
            self.started = true;
        }
        self.t += dt;
        let p = &mut g.player;
        p.yaw = 0.6 + (self.t * 0.05).sin() * 1.2;
        p.pitch = -0.25 + (self.t * 0.13).sin() * 0.15;
        let fwd = math::v3(p.yaw.sin(), 0.0, -p.yaw.cos());
        p.body.pos = p.body.pos + fwd * (10.0 * dt);
        p.body.pos.y = 90.0 + (self.t * 0.2).sin() * 12.0;
        g.frame(None, &app.settings, dt);
        self.t >= 180.0
    }

    fn record(&mut self, app: &App, work_ms: f32, frame_ms: f32) {
        if !self.started {
            return;
        }
        let s = app.game.as_ref().and_then(|g| g.renderer.as_ref()).map(|r| r.stats).unwrap_or_default();
        self.frames.push((work_ms, frame_ms, s.draws, s.tris));
    }

    fn report(mut self) {
        if self.frames.is_empty() {
            println!("bench: no frames");
            return;
        }
        let n = self.frames.len();
        let draws = self.frames.iter().map(|f| f.2 as f64).sum::<f64>() / n as f64;
        let tris = self.frames.iter().map(|f| f.3 as f64).sum::<f64>() / n as f64;
        let max_tris = self.frames.iter().map(|f| f.3).max().unwrap_or(0);
        let max_draws = self.frames.iter().map(|f| f.2).max().unwrap_or(0);
        self.frames.sort_by(|a, b| a.1.total_cmp(&b.1));
        let median = self.frames[n / 2].1;
        let p95 = self.frames[n * 95 / 100].1;
        let worst = self.frames[n - 1].1;
        println!(
            "bench: {n} frames, median {median:.1} ms ({:.0} fps), p95 {p95:.1} ms, worst {worst:.1} ms, draws avg {draws:.1} max {max_draws}, tris avg {tris:.0} max {max_tris}",
            1000.0 / median
        );
    }
}
