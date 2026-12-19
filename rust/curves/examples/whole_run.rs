//! Times the library on one whole run of the curve jobs in the fixtures, the same jobs as
//! rust/tools/time_whole_run.py gives the app's Python: reading the sample files, every preview, every fit-curve
//! case, every point count and every GraphicEQ text of finite filters (no comparing):
//!
//!     cargo run --release --example whole_run [runs]
//!
//! Writes reports\curves-whole-run-rust.json in the project folder.
use std::time::Instant;

use curves::{count_points, graphic_eq_text, load_curves, preview_curve, read_curve_file, Filter, Site, TargetAdjust};
use serde_json::Value;

fn main() {
    let here = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = here.join("..").join("..");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(here.join("tests").join("fixtures").join("curves.json")).unwrap(),
    )
    .unwrap();
    let runs: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(3);
    let paths: Vec<String> =
        fx["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().to_owned()).collect();
    let site_of = |v: &Value| -> Site { serde_json::from_value(v.clone()).unwrap() };

    let one_run = || {
        let files: std::collections::HashMap<&str, String> = paths
            .iter()
            .map(|p| (p.as_str(), read_curve_file(&std::fs::read(root.join(p)).unwrap()).unwrap()))
            .collect();
        let text = |r: &Value| -> String {
            if let Some(p) = r.get("file").and_then(Value::as_str) {
                files[p].clone()
            } else if let Some(c) = r.get("crafted").and_then(Value::as_str) {
                fx["crafted"][c].as_str().unwrap().to_owned()
            } else {
                let name = r["bytes"].as_str().unwrap();
                fx["bytes"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap()["text"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            }
        };
        for p in fx["previews"].as_array().unwrap() {
            let owned: Vec<String> = p["texts"].as_array().unwrap().iter().map(&text).collect();
            let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
            let _ = preview_curve(&site_of(&p["site"]), &refs);
        }
        for c in fx["loads"].as_array().unwrap() {
            let owned: Vec<String> = c["measurements"].as_array().unwrap().iter().map(&text).collect();
            let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
            let adjust: TargetAdjust = serde_json::from_value(c["adjust"].clone()).unwrap();
            let _ = load_curves(&site_of(&c["site"]), &adjust, &refs, &text(&c["target"]));
        }
        for c in fx["count_points"].as_array().unwrap() {
            let _ = count_points(&text(c));
        }
        for g in fx["graphic"].as_array().unwrap() {
            let fl = g["filters"].as_array().unwrap();
            if fl.iter().all(|f| ["freq", "gain", "q"].iter().all(|k| f[*k].is_number())) {
                let filters: Vec<Filter> = fl
                    .iter()
                    .map(|f| {
                        Filter::new(
                            f["type"].as_str().unwrap(),
                            f["freq"].as_f64().unwrap(),
                            f["gain"].as_f64().unwrap(),
                            f["q"].as_f64().unwrap(),
                        )
                    })
                    .collect();
                let _ = graphic_eq_text(&filters, g["rate"].as_f64().unwrap());
            }
        }
    };
    one_run(); // (the kept smoothing and grids made, as in the app after its first use)
    let times: Vec<f64> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            one_run();
            t.elapsed().as_secs_f64()
        })
        .collect();
    println!(
        "the Rust library, one whole run: {}",
        times.iter().map(|t| format!("{t:.4} s")).collect::<Vec<_>>().join(", ")
    );
    let reports = root.join("reports");
    if std::fs::create_dir_all(&reports).is_ok() {
        let list = times.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ");
        let _ = std::fs::write(reports.join("curves-whole-run-rust.json"), format!("{{\"seconds\": [{list}]}}\n"));
    }
}
