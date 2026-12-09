//! With `gizlet-os`, raylib-sys links a raylib built elsewhere: Gizlet
//! runtime 1's libraylib.so, in the directory GIZLET_RAYLIB_LIB names.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("emscripten") {
        // The final link reads these directly, outside rustc's dependency tracking.
        for path in ["assets/fonts", "web/runtime.js", "web/saves.js"] {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    if std::env::var_os("CARGO_FEATURE_GIZLET_OS").is_none() {
        return;
    }
    if let Some(dir) = std::env::var_os("GIZLET_RAYLIB_LIB") {
        println!("cargo:rustc-link-search=native={}", dir.to_string_lossy());
    }
}
