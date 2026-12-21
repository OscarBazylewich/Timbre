//! Find… over about 55,000 online rows (EW-F27): the rows are made once per list, then each key's search answers at
//! once. (1.7.17 made them again at every key and took half a second to sort them; measured here 2026-12-21 on this
//! PC: about 0.2 s to make them, 2 to 9 ms a key.)

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{ask, data};
use find::{Find, Line, Tab, View};
use store::Kind;
use testkit::checks;

#[test]
fn a_search_over_55000_rows() {
    let mut c = checks();
    let d = data();
    let rows: Vec<databases::Row> = (0..55_000)
        .map(|i| databases::Row {
            id: format!("id{i}"),
            kind: if i % 7 == 0 { "t" } else { "m" }.to_owned(),
            name: format!("Brand{} Model {i} Pro", i % 300),
            sub: format!("Brand{}", i % 300),
            site: format!("Site {}", i % 40),
            link: None,
            rig: ["5128", "711?", "", "43AG"][i % 4].to_owned(),
            form: ["iem", "hp", ""][i % 3].to_owned(),
        })
        .collect();
    let online = Arc::new(rows);
    let find = Find::new(d.words.clone());
    let v = View {
        inputs: &d.inputs,
        app_rigs: &d.app_rigs,
        pc: &d.pc,
        pc_rigs: &d.pc_rigs,
        scanning: false,
        online: &online,
        loading: false,
        sites: &d.sites,
        downloads: &d.downloads,
        home: &d.home,
        offline: false,
    };
    let t = Instant::now();
    let first = find.rows(&ask(Kind::Measurement, Tab::All, ""), &v);
    let made = t.elapsed();
    let mut keys: Vec<(&str, Duration, usize)> = Vec::new();
    for (tab, w) in
        [(Tab::All, "b"), (Tab::All, "brand1"), (Tab::All, "brand12 model"), (Tab::All, ""), (Tab::Db, "model")]
    {
        let t = Instant::now();
        let a = find.rows(&ask(Kind::Measurement, tab, w), &v);
        keys.push((w, t.elapsed(), a.lines.iter().filter(|l| matches!(l, Line::Row { .. })).count()));
    }
    let slowest = keys.iter().map(|k| k.1).max().unwrap_or_default();
    c.check(
        "find: a search over 55,000 online rows answers a key within 0.05 s once its rows are made (made once per \
         list, within 1 s); only the rows shown go to the page",
        made <= testkit::seconds(1.0)
            && slowest <= testkit::seconds(0.05)
            && first.lines.len() < 200
            && keys.iter().all(|k| k.2 <= 400 + 4),
        &(made, keys),
    );
}
