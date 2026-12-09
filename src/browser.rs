//! One browser animation frame owns one game update. The player can stop the
//! clock without giving the sandboxed game focus.
use crate::{
    app::{App, Screen},
    draw_frame,
};
use raylib_sys as ffi;
use std::{
    cell::Cell,
    ffi::{c_char, c_void, CString},
    time::Instant,
};

unsafe extern "C" {
    fn rustcraft_watch_activity(suspend: extern "C" fn(*mut c_void), state: *mut c_void);
    fn rustcraft_guest_active() -> i32;
    fn rustcraft_screen_pixels(axis: i32) -> i32;
    fn rustcraft_status_error(message: *const c_char);
    fn emscripten_set_main_loop_arg(
        callback: extern "C" fn(*mut c_void),
        arg: *mut c_void,
        fps: i32,
        simulate_infinite_loop: i32,
    );
}

pub fn startup_error(message: &str) {
    eprintln!("rustcraft: {message}");
    let msg = CString::new(message).unwrap_or_else(|_| c"Could not open browser saves".to_owned());
    unsafe { rustcraft_status_error(msg.as_ptr()) };
}

pub fn viewport() -> (i32, i32) {
    unsafe { (rustcraft_screen_pixels(0), rustcraft_screen_pixels(1)) }
}

struct Browser {
    app: App,
    target: Option<(ffi::RenderTexture2D, i32, i32)>,
    scale: f32,
    last: Instant,
    active: bool,
}

pub fn run(app: App, scale: f32) {
    let state = Box::new(Browser { app, target: None, scale, last: Instant::now(), active: false });
    // Both callbacks and their state live for the lifetime of this page.
    let ptr = Box::into_raw(state).cast();
    unsafe {
        rustcraft_watch_activity(suspend, ptr);
        emscripten_set_main_loop_arg(frame, ptr, 0, 0);
    }
}

extern "C" fn suspend(ptr: *mut c_void) {
    let state = unsafe { &mut *ptr.cast::<Browser>() };
    if std::mem::take(&mut state.active) {
        state.app.audio.foreground(false);
        if state.app.screen == Screen::Playing {
            state.app.save_now();
        }
    }
}

extern "C" fn frame(ptr: *mut c_void) {
    if unsafe { rustcraft_guest_active() == 0 } {
        suspend(ptr);
        return;
    }
    let state = unsafe { &mut *ptr.cast::<Browser>() };
    let app = &mut state.app;
    let now = Instant::now();
    let dt = now.duration_since(state.last).as_secs_f32().min(0.1);
    state.last = now;
    let dt = if state.active {
        dt
    } else {
        app.audio.foreground(true);
        0.0
    };
    state.active = true;
    let (w, h) = viewport();
    unsafe {
        if (ffi::GetScreenWidth(), ffi::GetScreenHeight()) != (w, h) {
            ffi::SetWindowSize(w, h);
        }
    }
    app.fps = app.fps * 0.95 + 0.05 / dt.max(0.001);
    app.controls.poll_browser(dt, unsafe { ffi::GetTime() }, app.editing_text());
    app.update(dt);
    draw_frame(app, &mut state.target, state.scale, None);
    app.frame_ms = app.frame_ms * 0.9 + now.elapsed().as_secs_f32() * 100.0;
    // Read-only observations of completed frames for the browser playtests.
    SCREEN.set(app.screen as i32);
    TIME.set(app.time);
    YAW.set(app.game.as_ref().map_or(0.0, |g| g.player.yaw));
}

thread_local! {
    static SCREEN: Cell<i32> = const { Cell::new(-1) };
    static TIME: Cell<f32> = const { Cell::new(0.0) };
    static YAW: Cell<f32> = const { Cell::new(0.0) };
}

#[no_mangle]
pub extern "C" fn rustcraft_screen() -> i32 {
    SCREEN.get()
}
#[no_mangle]
pub extern "C" fn rustcraft_time() -> f32 {
    TIME.get()
}
#[no_mangle]
pub extern "C" fn rustcraft_yaw() -> f32 {
    YAW.get()
}
