//! Find…'s rows of the online entries (databases.py's status with its items): one row per entry of the lists in use,
//! about 55,000, made once per list and given again until the lists change (Find… asks every half second while they
//! load).

use std::sync::{Arc, Mutex};

use crate::lists::{Entry, Lists, lock};

/// One online entry as Find… lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    /// The kind's first letter: "m" a measurement, "t" a target.
    pub kind: String,
    pub name: String,
    /// The brand, AutoEq's "source · form", or a target's group.
    pub sub: String,
    /// The database's name.
    pub site: String,
    /// The link that opens the entry on its website (a list-only database's entries only).
    pub link: Option<String>,
    /// The rig tag ("5128", "711?", "" when unknown), when the rows were asked for with the rig tags.
    pub rig: String,
    /// The device type: "iem", "hp", "earbud", or "" when nothing says.
    pub form: String,
}

struct Made {
    of: Arc<Vec<Entry>>,
    with_rig: bool,
    rows: Arc<Vec<Row>>,
}

/// The rows of the lists in use, kept: asked for again while the lists are the same (and with the same choice of
/// rig tags), they are the same rows, not made again.
#[derive(Default)]
pub struct Rows {
    made: Mutex<Option<Made>>,
}

impl Rows {
    pub fn new() -> Rows {
        Rows::default()
    }

    /// A row for every entry of the lists in use, each with its rig tag from `rig` (the studio's: the rig of the
    /// entry's source), or "" without.
    pub fn of(&self, lists: &Lists, rig: Option<&dyn Fn(&Entry) -> String>) -> Arc<Vec<Row>> {
        let items = lists.items();
        let mut made = lock(&self.made);
        if let Some(m) = made.as_ref().filter(|m| Arc::ptr_eq(&m.of, &items) && m.with_rig == rig.is_some()) {
            return m.rows.clone();
        }
        let rows: Arc<Vec<Row>> = Arc::new(
            items
                .iter()
                .map(|e| Row {
                    id: e.id.clone(),
                    kind: e.kind.chars().next().map(String::from).unwrap_or_default(),
                    name: e.name.clone(),
                    sub: e.sub.clone(),
                    site: e.site.clone(),
                    link: e.link.clone(),
                    rig: rig.map(|r| r(e)).unwrap_or_default(),
                    form: e.form.clone().unwrap_or_else(|| lists.item_form(e).to_owned()),
                })
                .collect(),
        );
        *made = Some(Made { of: items, with_rig: rig.is_some(), rows: rows.clone() });
        rows
    }
}
