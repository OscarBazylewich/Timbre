//! The events the app's own Rust sends the pages (plan 2.9), by name; each payload's type is in studio's tables
//! (studio::contract), from which the page's types are made. The parts' units add theirs as they send them. One comes
//! the other way, from a page: PAGE_FAULT and SAVES_DONE.

/// A message from another window (plan 2.10): studio::windows::Told.
pub const TOLD: &str = "told";
/// The main window hides (its web view goes a while later): nothing.
pub const WINDOW_HIDING: &str = "window-hiding";
/// The app quits: the main window's page ends its saves and answers with SAVES_DONE.
pub const QUITTING: &str = "quitting";
/// From the main window's page: nothing of it is on its way to a file any more.
pub const SAVES_DONE: &str = "saves-done";
/// A press on a title bar: none (a page's own press carries its name).
pub const POINTER_PRESSED: &str = "pointer-pressed";
/// The entry Help shows next.
pub const HELP_ENTRY: &str = "help-entry";
/// The pointer over the main window's Maximize, or pressing it: studio::windows::MaxButton.
pub const MAX_BUTTON: &str = "max-button";
/// Where Adjust the target's window lies over the main window's page, each time one of them shows, moves or gets another
/// size (none: it has gone): studio::windows::OverPage.
pub const ADJUST_PLACE: &str = "adjust-place";
/// The main window goes to a screen: studio::windows::Nav.
pub const NAV: &str = "nav";
/// From a page: a fault of its own, for the log (faults.rs): studio::windows::PageFault.
pub const PAGE_FAULT: &str = "page-fault";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_s_events_are_the_contract_s() {
        let mut c = testkit::checks();
        let ours = [
            TOLD,
            WINDOW_HIDING,
            QUITTING,
            SAVES_DONE,
            POINTER_PRESSED,
            HELP_ENTRY,
            MAX_BUTTON,
            ADJUST_PLACE,
            NAV,
            PAGE_FAULT,
        ];
        let missing: Vec<&str> =
            ours.into_iter().filter(|e| !studio::contract::events().any(|(_, x)| x.name == *e)).collect();
        c.check(
            "events: every event the app sends or hears is in the contract's tables, so the page has its payload's type",
            missing.is_empty(),
            &missing,
        );
    }
}
