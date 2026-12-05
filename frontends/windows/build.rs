fn main() {
    println!("cargo:rerun-if-changed=teime.def");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
        println!("cargo:rustc-cdylib-link-arg=/DEF:{dir}/teime.def");
    }
}
