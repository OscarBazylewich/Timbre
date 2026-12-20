# AutoEQ Studio's Rust code

The app is moving to Rust, with its screens in Svelte and TypeScript (`..\web\`, when it exists). Each part here is a
library with its own tests; the Python app keeps working as it is until the new app replaces it. The Rust version
is pinned in `rust-toolchain.toml`.

- `curves\`: measurement and target files read onto the app's frequency grid, levelled, smoothed and averaged, the
  target adjustments, the filter formulas and the GraphicEQ text. `curves\BEHAVIOUR.md` says what each step does.
- `base\`: what every other part builds on: the app's folders (installed, portable, test build and the stand-ins),
  one-step file writes that survive a power cut, files set aside as `.bad`, safe names, JSON written and read as the
  Python app does, the log, the clock, and the write guard that keeps tests inside their own folders.
- `testkit\`: for tests only: each test binary gets its own stand-in folders (Equalizer APO's files byte for byte,
  the sample curves, small database lists), plain-words checks and a fixed clock.
- `rules\`: the project's rules as tests: no JavaScript engine and none of squig.link's code anywhere, files written
  only through `base`, web access only in `net`, Windows' registry and shell only in `winsys`, no remote content in
  the page, and the text rules.
- `check\`: the runner of every check (formatting, clippy, the tests, the page's checks and tests, later the
  end-to-end tests): one line per part, a FAIL line per failed check, the slowest tests, exit 0, 1 or 2.
- `eqset\`: Make an EQ's settings (defaults, limits, choices, loading and saving as 1.7.17 does), the EQ apps
  (`eqset\data\eq_apps.json`, the table from now on) and the layouts, and the rules of the settings boxes.
- `eqtext\`: Equalizer APO's filter lines, EQ text from APO, REW and Peace, a profile file's summary, and the
  loudness measure that the on/off hotkey and Listen share.
- `fit\`: Best fit (a stub until its unit builds it); its recorded results are in `fit\tests\fixtures\fit.json`.
- `store\`: Make an EQ's own files: Targets, Measurements, History, Listen's EQs, where an added file came from,
  and the bring-over from AutoEQ Local, each written in 1.7.17's exact bytes.
- `switcher\`: the device switcher's files: settings.json, profiles, devices, switcher.txt and Equalizer APO's
  config.txt, with their key order, unknown keys, encodings and line ends kept.
- `tools\`: the recorders, which run the Python app's own functions on a temporary copy of it and save what they
  give as the fixtures the Rust parts are checked against. `fixtures_common.py` is their shared kit: it always
  takes the Python app as tagged `python-final` from git (`--self-test` checks the kit in about 5 s). The recorders:
  `record_curve_fixtures.py`, `record_base_fixtures.py`, `record_eqset_fixtures.py`, `record_eqtext_fixtures.py`,
  `record_fit_fixtures.py` (about 8 minutes on 8 processes; `--again <run>` runs chosen runs again and compares
  them), `record_store_fixtures.py`, `record_switcher_fixtures.py`. `make_char_tables.py` and
  `make_loudness_tables.py` write two generated tables of `curves\src`.

Commands (from this folder; Rust from https://rustup.rs):

    cargo run -p check --release --             every check of the new app in one run (about 15 seconds now)
    cargo run -p check --release -- --since main --quick
                                                only what a branch's changes can affect
    cargo test --workspace                      every Rust test, about 10 seconds once built
    cargo fmt --check                           the code's layout (rustfmt.toml: 120 columns)
    cargo clippy --workspace --all-targets -- -D warnings
    cargo run --release --example speed         times the curves library on the sample files
    cargo run --release --example whole_run     one whole run of the fixtures' jobs (rust\tools\time_whole_run.py: the app's time)

After a change to how the Python app reads curves, record the fixtures again (from the project folder):

    .venv\Scripts\python.exe rust\tools\record_curve_fixtures.py
