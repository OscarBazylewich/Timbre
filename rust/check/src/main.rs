//! The program: `cargo run -p check --release -- [options]` from the rust folder (lib.rs says what it does).

fn main() {
    // (the write guard off, or on in a test's copy of the runner: AUTOEQSTUDIO_TEST_ROOTS)
    base::guard::start();
    // (a runner that can't be put in a job still runs: each part's programs are in jobs of their own)
    let _ = check::procs::contain_this_process();
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(check::run::main_with(&args));
}
