// The DLL's build also writes an .ico from the same images; only the resource is used here.
#[allow(dead_code)]
#[path = "../build/icon.rs"]
mod icon;

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../build/icon.rs");
    println!("cargo:rerun-if-changed=te-settings.manifest");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let dir = env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
        // Visual styles and per-monitor DPI awareness come from the manifest, which link.exe
        // embeds itself, so the build needs no resource compiler.
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}/te-settings.manifest");
        // The te.ime icon for the window, the taskbar and the Start menu shortcut.
        let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo"));
        let res = out.join("te-settings.res");
        fs::write(&res, icon::res_file(&icon::images())).expect("write te-settings.res");
        println!("cargo:rustc-link-arg-bins={}", res.display());
    }
}
