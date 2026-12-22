fn main() {
    // The shared diagnostics module calls MiniDumpWriteDump.
    println!("cargo:rustc-link-lib=dbghelp");
    // Windows gives the main thread 1 MiB. Opening a second window or a web
    // view from there needs more. Elsewhere 8 MiB is usual.
    println!("cargo:rustc-link-arg-bins=/STACK:8388608");

    let icon = "../src-tauri/icons/icon.ico";
    println!("cargo:rerun-if-changed={icon}");
    tauri_winres::WindowsResource::new()
        .set_icon(icon)
        .set("ProductName", "Rillmux Rune")
        .set("FileDescription", "Rillmux Rune")
        .compile()
        .expect("embed the icon and version");
}
