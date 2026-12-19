//! Builds the native runner: compiles the generated C (build/recomp, derived
//! from the user's .ipa and never committed) with the shared runtime from
//! red-check, in native mode (RC_NATIVE: no loop budget).
//!
//! Env override: RED_RECOMP_DIR (default <repo>/build/recomp).
//!
//! With feature `dll` (release builds) the game's C is left out: it is loaded
//! at start from rc_game.dll (see src/game.rs), so the exe holds no game code.

use std::path::PathBuf;

fn main() {
    let pkg = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let runtime = pkg.join("../red-check/runtime");
    let dll = std::env::var_os("CARGO_FEATURE_DLL").is_some();
    let recomp = std::env::var("RED_RECOMP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| pkg.join("../../build/recomp"));
    println!("cargo:rerun-if-env-changed=RED_RECOMP_DIR");
    println!("cargo:rerun-if-changed={}", runtime.display());
    println!("cargo:rerun-if-changed={}", recomp.display());
    if !dll {
        game_c(&runtime, &recomp);
    }

    // PVRTC decoder (vendor/PVRTDecompress, MIT).
    println!("cargo:rerun-if-changed=native/pvrtc.cpp");
    cc::Build::new().cpp(true).file(pkg.join("native/pvrtc.cpp")).opt_level(2).warnings(false).compile("red_pvrtc");

    gl_bindings();
    // CARGO_CFG_TARGET_OS: the system being built for (build.rs itself runs on the build machine).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // SDL3 (static) reads audio device names from the registry.
        println!("cargo:rustc-link-lib=advapi32");
        // A symbol map next to the exe, to name the code a --watchdog sample was in.
        println!("cargo:rustc-link-arg-bins=/MAP");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // SDL loads libusb-1.0.dylib by bare name (Xbox One / Series controllers
        // over USB); dyld tries such a name against the caller's rpaths, so this
        // finds the copy next to red-run (tools/build-libusb-mac.sh).
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path");
    }
}

/// Compiles the generated C (developer builds) into the exe.
fn game_c(runtime: &std::path::Path, recomp: &std::path::Path) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(recomp)
        .unwrap_or_else(|_| panic!("{} missing: run `red-analyze recompile <ipa> build all` first", recomp.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .collect();
    files.sort();
    for f in &files {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    // One small library per generated file, compiled on all cores at once
    // (the cc crate alone compiles them one after another).
    files.insert(0, runtime.join("rc_runtime.c"));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(f) = files.get(i) else { break };
                cc::Build::new()
                    .file(f)
                    .include(runtime)
                    .define("RC_NATIVE", None)
                    .opt_level(2)
                    .warnings(false)
                    // gcc / clang (Linux, macOS): never fuse a*b+c into one FMA.
                    // The game's VFP multiplies and adds round separately; fusing
                    // would change results on ARM hosts (Apple Silicon).
                    // (MSVC for x64 never fuses without /arch:AVX2.)
                    .flag_if_supported("-ffp-contract=off")
                    .cargo_metadata(false)
                    .compile(&format!("rc_game_native_{i}"));
            });
        }
    });
    let out = std::env::var("OUT_DIR").unwrap();
    println!("cargo:rustc-link-search=native={out}");
    for i in 0..files.len() {
        // whole-archive: every object kept, and no library order to get right
        // for the cross references between them (GNU ld).
        println!("cargo:rustc-link-lib=static:+whole-archive=rc_game_native_{i}");
    }
}

/// GL bindings for the GLES layer (the same set touchHLE generates).
fn gl_bindings() {
    use gl_generator::{Api, Fallbacks, GlobalGenerator, Profile, Registry};
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let mut f = std::fs::File::create(out.join("gl21compat.rs")).unwrap();
    Registry::new(
        Api::Gl,
        (2, 1),
        Profile::Compatibility,
        Fallbacks::None,
        [
            "GL_EXT_framebuffer_object",
            "GL_EXT_texture_filter_anisotropic",
            "GL_EXT_texture_lod_bias",
            "GL_ARB_matrix_palette",
            "GL_ARB_vertex_blend",
            "GL_EXT_blend_subtract",
        ],
    )
    .write_bindings(GlobalGenerator, &mut f)
    .unwrap();
    let mut f = std::fs::File::create(out.join("gles11.rs")).unwrap();
    Registry::new(
        Api::Gles1,
        (1, 1),
        Profile::Core,
        Fallbacks::None,
        [
            "GL_OES_framebuffer_object",
            "GL_OES_rgb8_rgba8",
            "GL_EXT_texture_filter_anisotropic",
            "GL_IMG_texture_compression_pvrtc",
            "GL_EXT_texture_lod_bias",
            "GL_EXT_texture_format_BGRA8888",
            "GL_OES_draw_texture",
            "GL_OES_mapbuffer",
            "GL_OES_compressed_paletted_texture",
            "GL_OES_matrix_palette",
            "GL_OES_blend_subtract",
        ],
    )
    .write_bindings(GlobalGenerator, &mut f)
    .unwrap();
}
