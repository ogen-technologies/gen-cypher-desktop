mod abi {
    include!(concat!(env!("OUT_DIR"), "/contract.rs"));
}
mod backups;
mod colors;
mod commands;
mod device;
mod engine;
mod envelope;
mod error;
mod files;
mod ipc;
mod isolation;
mod keys;
mod operation;
mod profiles;
mod protection;
mod replacement;
mod shell;
mod storage;
mod viewer;

#[unsafe(no_mangle)]
extern "C" fn gcd_logo() -> *const libc::c_char {
    concat!(include_str!("../ui/gen-cypher.svg"), "\0")
        .as_ptr()
        .cast()
}

fn main() {
    if std::env::args_os().skip(1).eq(["--version"]) {
        println!("Gen-Cypher Desktop {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // Restrict the GTK chooser to local GIO paths before starting any thread.
    unsafe {
        std::env::set_var("GIO_USE_VFS", "local");
        std::env::set_var("GIO_USE_VOLUME_MONITOR", "unix");
    }
    std::panic::set_hook(Box::new(|_| {
        eprintln!("Gen-Cypher Desktop · erreur interne, arrêt sécurisé.")
    }));
    let mode = std::env::args_os().nth(1);
    let result = isolation::init(mode.is_some()).and_then(|_| {
        match mode.as_deref().and_then(|m| m.to_str()) {
            Some("--engine") => engine::start(),
            Some("--viewer") => viewer::start(),
            None => shell::start(),
            _ => Err(error::INVALID),
        }
    });
    if let Err(e) = result {
        eprintln!("Gen-Cypher Desktop · {}", e.0);
        std::process::exit(1);
    }
}
