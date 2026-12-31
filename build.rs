use std::{env, path::PathBuf, process::Command};
fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=GEN_CYPHER_DESKTOP_CFLAGS");
    println!("cargo:rerun-if-changed=native");
    let mut constants = String::new();
    for line in std::fs::read_to_string("native/contract.h")
        .unwrap()
        .lines()
    {
        if let Some(def) = line.strip_prefix("#define GCD_") {
            let (name, value) = def.split_once(' ').unwrap();
            let value = value.parse::<i32>().unwrap();
            constants.push_str(&format!("pub const {name}: i32 = {value};\n"));
        }
    }
    std::fs::write(out.join("contract.rs"), constants).unwrap();
    let flags = env::var("GEN_CYPHER_DESKTOP_CFLAGS").unwrap_or_else(|_| {
        let res = Command::new("pkg-config")
            .args([
                "--cflags",
                "webkitgtk-6.0",
                "tss2-esys",
                "gstreamer-app-1.0",
                "gstreamer-video-1.0",
                "poppler-glib",
                "libseccomp",
                "libsecret-1",
            ])
            .output()
            .unwrap();
        assert!(
            res.status.success(),
            "{}",
            String::from_utf8_lossy(&res.stderr)
        );
        String::from_utf8(res.stdout).unwrap()
    });
    // Replacing members in an existing archive preserves their previous order
    // and may retain obsolete modules across incremental builds.
    let archive = out.join("libplatform.a");
    if archive.try_exists().unwrap() {
        std::fs::remove_file(&archive).unwrap();
    }
    let mut ar = Command::new("ar");
    ar.arg("crsD").arg(archive);
    for module in [
        "tpm",
        "shell",
        "header",
        "viewer",
        "selection",
        "isolation",
        "secret",
        "pattern",
        "access",
    ] {
        let file = format!("native/{module}.c");
        let obj = out.join(format!("{module}.o"));
        assert!(
            Command::new("cc")
                .args([
                    "-std=gnu17",
                    "-O2",
                    "-g0",
                    "-fPIC",
                    "-fstack-protector-strong",
                    "-D_FORTIFY_SOURCE=3",
                    "-Wall",
                    "-Wextra",
                    "-Wno-unused-parameter",
                    "-Werror=implicit-function-declaration"
                ])
                .args(flags.split_whitespace())
                .arg("-c")
                .arg(file)
                .arg("-o")
                .arg(&obj)
                .status()
                .unwrap()
                .success()
        );
        ar.arg(obj);
    }
    assert!(ar.status().unwrap().success());
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=platform");
    for lib in [
        "webkitgtk-6.0",
        "javascriptcoregtk-6.0",
        "gtk-4",
        "gio-2.0",
        "gobject-2.0",
        "glib-2.0",
        "gdk_pixbuf-2.0",
        "poppler-glib",
        "cairo",
        "gstapp-1.0",
        "gstvideo-1.0",
        "gstreamer-1.0",
        "tss2-esys",
        "tss2-mu",
        "tss2-tctildr",
        "seccomp",
        "secret-1",
        "m",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
