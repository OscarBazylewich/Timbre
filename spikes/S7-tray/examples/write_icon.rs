//! Writes icons\icon.ico (the program's own icon, which tauri-build puts into the exe) from icon.rs's drawing:
//! `cargo run --example write_icon`. tests\icon_file.rs checks that the file kept is the drawing's.

fn main() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons").join("icon.ico");
    std::fs::write(&path, s7_tray::icon::ico_file()).expect("icons\\icon.ico written");
    println!("{} written", path.display());
}
