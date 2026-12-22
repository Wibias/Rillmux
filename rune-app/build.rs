fn main() {
    // The shared diagnostics module calls MiniDumpWriteDump.
    println!("cargo:rustc-link-lib=dbghelp");
    // Windows gives the main thread 1 MiB. Opening a second window or a web
    // view from there needs more. Elsewhere 8 MiB is usual.
    println!("cargo:rustc-link-arg-bins=/STACK:8388608");
}
