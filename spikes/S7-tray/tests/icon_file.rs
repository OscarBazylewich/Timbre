//! The program's icon file is the drawing's (icon.rs): written by `cargo run --example write_icon`.

#[test]
fn the_programs_icon_file_is_the_drawn_icon() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons").join("icon.ico");
    let kept = std::fs::read(&path).expect("icons\\icon.ico");
    assert!(
        kept == s7_tray::icon::ico_file(),
        "icons\\icon.ico is not icon.rs's drawing: cargo run --example write_icon"
    );
}
