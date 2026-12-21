fn main() {
    // (Windows 10 and 11 named as supported in the exe's manifest: Windows makes a layered child window, the one over
    // the Maximize button, only for a program that says so; the Tauri trial's manifest)
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri-build");
}
