//! The owner's look (look.ps1 starts `s7-tray --look` on the owner's own desktop, asked first) tried here on a
//! desktop of its own instead: its icon, tooltip, menu, a balloon and Exit, with no hotkey and no window.

mod common;

use common::{Desktop, Run, Shell, find_menu, limit, menu_gone, menu_items, menu_key, scratch, tray_message};
use windows::Win32::UI::WindowsAndMessaging::WM_CONTEXTMENU;

const VK_DOWN: u16 = 0x28;
const VK_RETURN: u16 = 0x0D;

fn hilited(menu: isize) -> Option<usize> {
    menu_items(menu).iter().position(|i| i["state"].as_u64().unwrap_or(0) & 0x80 != 0)
}

/// Down until the item at `target` is lit, then Enter.
fn choose(menu: isize, target: usize) {
    for _ in 0..20 {
        let before = hilited(menu);
        menu_key(menu, VK_DOWN);
        let mut now = before;
        for _ in 0..200 {
            now = hilited(menu);
            if now != before {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if now == Some(target) {
            menu_key(menu, VK_RETURN);
            return;
        }
    }
    panic!("the keys never reached item {target}");
}

#[test]
fn the_look_shows_demo_js_device_with_a_test_name_and_no_hotkey_and_exit_ends_it() {
    let desk = Desktop::new("look");
    let shell = Shell::start(&desk);
    let work = scratch("look");
    let run = Run::start(common::EXE, &["--look", "--mode", "light"], &desk, &work, &[]);
    assert!(shell.wait(limit(20.0), |r| r.iter().any(|x| x.message == 4)), "the look's icon went in");
    let add = shell.records().into_iter().find(|r| r.message == 0).expect("NIM_ADD");
    assert_eq!(add.tip_text(), "AutoEQ Studio (test)\nHeadphones (FiiO KA17)\nEQ: Truthear GATe (Diffuse field)");
    let tray = add.hwnd as isize;
    // (an EQ chosen: the balloon says it)
    tray_message(tray, add.callback, WM_CONTEXTMENU, add.uid, 400, 400);
    let menu = find_menu(&desk, run.pid, limit(10.0)).expect("the menu");
    choose(menu, 5);
    assert!(menu_gone(&desk, run.pid, limit(5.0)));
    assert!(
        shell.wait(limit(5.0), |r| r
            .iter()
            .any(|x| x.flags & 0x10 != 0 && x.info_text() == "EQ: Truthear GATe (HMS II.3)")),
        "the balloon of the EQ chosen"
    );
    // (Exit: the icon goes and the program ends)
    tray_message(tray, add.callback, WM_CONTEXTMENU, add.uid, 400, 400);
    let menu = find_menu(&desk, run.pid, limit(10.0)).expect("the menu again");
    let exit = menu_items(menu).iter().position(|i| i["text"] == "Exit AutoEQ Studio").expect("Exit");
    choose(menu, exit);
    assert_eq!(run.wait_exit(limit(10.0)), Some(0), "Exit ends the look");
    assert!(shell.records().iter().any(|r| r.message == 2), "its icon taken out");
    assert!(run.events().is_empty(), "the look prints nothing: {:?}", run.events());
}
