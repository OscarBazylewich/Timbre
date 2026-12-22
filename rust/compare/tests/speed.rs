//! The search over every online entry (about 55,000): the model's words are made once per search and each entry's
//! name read once, so a search finds its candidates at once (measured on this PC, 2026-12-21: about 31 ms, three runs;
//! making the test's lists takes about 0.6 s). A test program of its own: the runner runs each crate's `speed` with
//! nothing beside it.

mod common;

use std::time::Instant;

use common::*;
use databases::Site;
use testkit::checks;

#[test]
fn candidates_among_55000_entries() {
    let mut c = checks();
    let site = Site::new("Many", "Many", "https://many.test/");
    let items =
        (0..55_000).map(|i| entry(&format!("Brand{} Model {i} Pro", i % 300), "Many", &format!("M{i}"))).collect();
    let t = made_lists("55000 entries", &site, items, conf(&site.url, &["L", "R"]));
    let start = Instant::now();
    let found = compare::candidates(&t.world(), "Brand7 Model", compare::LIMIT, &mut Vec::new());
    let took = start.elapsed();
    c.check(
        "compare: the candidates among 55,000 online entries are found within a tenth of a second",
        found.len() == compare::LIMIT && took < testkit::seconds(0.1),
        &(found.len(), took),
    );
}
