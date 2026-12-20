use std::{
    env,
    path::{Path, PathBuf},
};

#[path = "gen/i18n.rs"]
mod i18n;

type Generator = fn(&Path, &Path) -> Result<(), String>;

const GENERATORS: &[(&str, Generator)] = &[("i18n", i18n::generate)];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=gen");
    let crate_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    for (name, generate) in GENERATORS {
        if let Err(message) = generate(&crate_dir, &out_dir) {
            eprintln!("eq-core build: generator `{name}` failed:\n{message}");
            std::process::exit(1);
        }
    }
}
