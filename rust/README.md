# Timbre's Rust code

The app is in Rust, with its screens in Svelte and TypeScript (`..\web\`). Each part here is a library with its own
tests. "1.7.17" and "the Python app" are the version before it, whose results the tests compare with. Its code is in
git's tags only. A file that the comments name as `app\...` is in the tag `python-final`. The tag `python-tools` has
`rust\tools\` (the recorders, Python scripts that made the tests' fixtures with 1.7.17's own functions; its
`rust\README.md` says what each one makes) and `spikes\` (the trials before each part was written, with what they
decided). The Rust version is pinned in `rust-toolchain.toml`.

- `curves\`: measurement and target files read onto the app's frequency grid, levelled, smoothed and averaged, the
  target adjustments, the filter formulas and the GraphicEQ text. `curves\BEHAVIOUR.md` says what each step does.
- `base\`: what every other part builds on: the app's folders (installed, portable, test build and the stand-ins),
  one-step file writes that survive a power cut, files set aside as `.bad`, safe names, JSON written and read as the
  Python app does, the log, the clock, and the write guard that keeps tests inside their own folders.
- `testkit\`: for tests only: each test binary gets its own stand-in folders (Equalizer APO's files byte for byte,
  the sample curves, small database lists) with Windows' Fonts folder, plain-words checks and a fixed clock.
- `rules\`: the project's rules as tests: no JavaScript engine and none of squig.link's code anywhere, files written
  only through `base`, web access only in `net`, Windows' registry and shell only in `winsys`, no remote content in
  the page, and the text rules.
- `check\`: the runner of every check (formatting, clippy, the tests, the page's checks and tests, the end-to-end
  tests): one line per part, a FAIL line per failed check, the slowest tests, exit 0, 1 or 2. It also makes the
  installer: `cargo run -p check --release -- installer`; `--test-build` makes "Timbre (test)", which never
  touches an installed Timbre, and `--try` installs, starts, updates and uninstalls that one in a temporary
  folder. `--try-back` does the same from 1.7.17's test build to the new one and back (about 5 minutes; it needs
  both git tags, Inno Setup 6, and a .venv with the packages of `git show python-final:app/requirements.txt`).
  `--lists` first downloads new lists of the online databases, for a first start without internet.
  `cargo run -p check --release -- download-all` downloads every curve of the online databases that are on in the
  installed Timbre. `cargo run -p check --release -- licenses` makes THIRD-PARTY-LICENSES.txt again: do it after a
  library is added, updated or removed (a test says when).
- `eqset\`: Make an EQ's settings (defaults, limits, choices, loading and saving as 1.7.17 does), the EQ apps
  (`eqset\data\eq_apps.json`, the table from now on) and the layouts, and the rules of the settings boxes.
- `eqtext\`: Equalizer APO's filter lines, EQ text from APO, REW and Peace, a profile file's summary, and the
  loudness measure that the on/off hotkey and Listen share.
- `fit\`: Best fit's core: an EQ grown one filter at a time. The app's method is the fit-method study's winner
  (`reports\fit-methods-2026-12-20\README.md`), checked against the study's own results (its bench tests read the
  reports folder); the Python app's method stays beside it, ported step by step from SciPy's trust-region least
  squares and checked against python-final's results in `fit\tests\fixtures\fit.json` (the whole bench, about 5
  minutes on 8 threads, is a bench test, run on demand). The December trial's fast method is kept behind a switch.
  The run as Calculate makes it: which counts to make, the early stop at the audible pick, the progress lines,
  Cancel and the pick, with 1.7.17's refusals word for word.
- `autoset\`: Best fit's automatic settings: the analysis of the loaded curves (SciPy's peak finding ported), the
  values with their reasons, Settings to try's words and the time estimate (`cache\timing.json`, as 1.7.17 keeps it).
- `store\`: Make an EQ's own files: Targets, Measurements, History, Listen's EQs, where an added file came from,
  and the bring-over from AutoEQ Local, each written in 1.7.17's exact bytes.
- `switcher\`: the device switcher: settings.json, profiles, devices, switcher.txt and Equalizer APO's config.txt,
  with their key order, unknown keys, encodings and line ends kept, and its actions (EQ off for now, Remove and
  Undo, Update and Undo, Rename, Delete, the bring-over from EQ Switcher, the APO check).
- `net\`: the app's only web access: the offline switch, the web client with its limits and redirects, the proxy
  rules 1.7.17 followed, and the stand-in fetcher that tests use instead of going online.
- `databases\`: the online lists (squig.link's sites, their configs and phone books, AutoEq's tree, the added
  databases), their cache and refresh rules, and the downloads (both channels, the 7-day mark, the copies already
  on this PC, the refusals that make a database list-only).
- `exports\`: Save filters' eight file types, byte for byte as 1.7.17 writes them, the convolution WAV included.
- `rigs\`: which rig a curve comes from and how that is known, the rig map, and a target converted to the
  measurement's rig (the rig data embedded from `rigs\data\`).
- `audio\`: Listen's sound: the test sounds, each version through its own filters, the crossfades, Same level,
  the volume's glide and the marker frequency, without waiting on a lock on the sound card's thread; your audio
  files read as the audio trial decided (symphonia, and libopus for Opus) and brought to the card's rate; Windows'
  default output device, with a silent stand-in in every test.
- `tracer\`: Trace a graph image: a picture read as 1.7.17 reads it (Qt's limits, white under transparent parts,
  the 16 MP scale), the grid, frame and calibration, the axis labels through a text reader, the default values and
  their marks, the arrow keys' steps, Click curve and Trace automatically, the curve tools, the points and files
  to save, and the automatic read's first part (the graph's grid, its labels, numbers drawn with fontdue where the
  reader can't read them, and the axes checks).
- `backup\`: Make a backup and Load a backup as 1.7.17 does (the .zip and its manifest, size limits against zip
  bombs, every file and its place on this PC checked before the first write), the moves of your files' folder,
  and the first start's bring-over.
- `library\`: This PC: the search of your folders for frequency-response files (never links, program folders or
  online-only files), grouped by device and kept in `cache\library.json` as 1.7.17 writes it.
- `find\`: Find's rows: the tabs and their counts, the typed words, the filters, the notes and each row's words
  and tooltip, over the app's files, This PC and the online lists.
- `compare\`: Other measurements of this model: every measurement of a model in the databases and on this PC,
  downloaded 6 at a time, levelled and compared on its rig, ranked for the target, and their average saved.
- `winsys\`: the app's calls to Windows: the registry (through one wrapper, with a stand-in for tests), the playback
  devices, the known folders, one running copy, the hotkeys, Start with Windows, opening files and web pages,
  Equalizer APO's tools and the restart; the tray (its icon, tooltip, balloons and menu, drawn in the demos' look),
  the clipboard (behind a wrapper with a stand-in), Windows' text reader and the small system calls.
- `studio\`: the service layer the page talks to, without Tauri: the contract's command and event tables, one
  module per part, and the page's types (`cargo run -p studio --example write_types` writes
  `..\web\src\lib\api\*.gen.ts`).
- `app\`: the program itself (Tauri): its start, its windows and the commands the page calls. Its example
  `e2e_launch` starts a test build on a Windows desktop of its own for the end-to-end tests (`npm run e2e` in
  `..\web\`).

Commands (from this folder; Rust from https://rustup.rs; building also needs cmake and Visual Studio's C compiler,
which build libopus):

    cargo run -p check --release --             every check of the app in one run (about 6 minutes)
    cargo run -p check --release -- --since main --quick
                                                only what a branch's changes can affect
    cargo run -p check --release -- --bench     only the bench tests, measurements every other run leaves out (fit's
                                                whole bench against Python: minutes), each with every processor
    cargo test --workspace                      every Rust test
    cargo fmt --check                           the code's layout (rustfmt.toml: 120 columns)
    cargo clippy --workspace --all-targets -- -D warnings
    cargo run --release --example speed         times the curves library on the sample files
    cargo run --release --example whole_run     one whole run of the fixtures' jobs
