fn main() {
    // The shared diagnostics module calls MiniDumpWriteDump.
    println!("cargo:rustc-link-lib=dbghelp");
    // Windows gives the main thread 1 MiB. Opening a second window or a web
    // view from there needs more. Elsewhere 8 MiB is usual.
    println!("cargo:rustc-link-arg-bins=/STACK:8388608");

    let icon = "assets/icon.ico";
    println!("cargo:rerun-if-changed={icon}");
    tauri_winres::WindowsResource::new()
        .set_icon(icon)
        .set("ProductName", "Rillmux")
        .set("FileDescription", "Rillmux")
        .compile()
        .expect("embed the icon and version");
}
