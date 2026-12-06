#[path = "build/icon.rs"]
mod icon;

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/icon.rs");
    println!("cargo:rerun-if-changed=teime.def");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let dir = env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
        println!("cargo:rustc-cdylib-link-arg=/DEF:{dir}/teime.def");

        // The profile icon lives in the DLL's resources: Windows reads it through
        // `IconFile` and `IconIndex`, and link.exe turns the .res into a resource section.
        let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo"));
        let images = icon::images();
        let res = out.join("teime.res");
        fs::write(&res, icon::res_file(&images)).expect("write teime.res");
        fs::write(out.join("teime.ico"), icon::ico_file(&images)).expect("write teime.ico");
        println!("cargo:rustc-cdylib-link-arg={}", res.display());
    }
}
