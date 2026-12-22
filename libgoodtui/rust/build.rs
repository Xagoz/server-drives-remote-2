// Compiles the bundled C core (csrc/goodtui.c) and links ncursesw. No dependencies.
use std::{env, path::PathBuf, process::Command};

fn pkg_config(args: &[&str]) -> Option<String> {
    let out = Command::new("pkg-config").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn main() {
    let src = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("csrc");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let cc = env::var("CC").unwrap_or_else(|_| "cc".into());
    let ar = env::var("AR").unwrap_or_else(|_| "ar".into());
    let lib = ["ncursesw", "ncurses"]
        .into_iter()
        .find(|l| pkg_config(&["--exists", l]).is_some());
    let cflags = lib.and_then(|l| pkg_config(&["--cflags", l])).unwrap_or_default();
    let libs = lib
        .and_then(|l| pkg_config(&["--libs", l]))
        .unwrap_or_else(|| "-lncursesw".into());

    let obj = out.join("goodtui.o");
    let ok = Command::new(&cc)
        .args(["-c", "-Os", "-fPIC"])
        .args(cflags.split_whitespace())
        .arg(src.join("goodtui.c"))
        .arg("-o")
        .arg(&obj)
        .status()
        .expect("goodtui: could not run the C compiler (set CC)")
        .success();
    assert!(ok, "goodtui: compiling goodtui.c failed (is the ncursesw dev package installed?)");
    let ok = Command::new(&ar)
        .arg("crs")
        .arg(out.join("libgoodtui.a"))
        .arg(&obj)
        .status()
        .expect("goodtui: could not run ar")
        .success();
    assert!(ok, "goodtui: ar failed");

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=goodtui");
    for tok in libs.split_whitespace() {
        if let Some(dir) = tok.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={dir}");
        } else if let Some(name) = tok.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={name}");
        }
    }
    println!("cargo:rerun-if-changed=csrc/goodtui.c");
    println!("cargo:rerun-if-changed=csrc/goodtui.h");
    println!("cargo:rerun-if-env-changed=CC");
}
