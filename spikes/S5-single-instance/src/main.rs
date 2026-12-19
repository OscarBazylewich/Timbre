//! s5-instance: a stand-in for the new app's start, for the spike's checks and for trying by hand. Test names only
//! (names.rs refuses any other, exit code 2). Each line on standard output says what happened.
//!
//!   s5-instance start <channel> [--mutex <name>] [--restarted] [--quit-ignored] [--end-with-input]
//!     start.py's main(): with --restarted, first wait up to 15 s for the old copy's channel to go ("waiting for the
//!     old copy", then "old copy gone" or "still there after 15 s"); then ask a running copy to show itself ("told
//!     the running copy", exit 0), else listen ("listening <process id>"), hold the mutex, say what each client did
//!     ("heard show", "heard quit", "heard other <hex>", "heard nothing") and end on "quit" ("quitting", exit 0).
//!     --quit-ignored: a copy that hears "quit" and stays. --end-with-input: also end when standard input closes
//!     (the check that started it has gone).
//!   s5-instance quit <channel> [--wait-ms <n>]
//!     The installer's --quit: ask the running copy to quit and wait up to 15 s (or n ms) for its process to end.
//!     Exit 0 when it ended or none ran, 1 when it still runs.
//!   s5-instance tell <channel> show|quit [--other-user]
//!     Tell without waiting. --other-user: the same-user check stood in to say "another user's program".
//!   s5-instance send <channel> <hex>
//!     Any program of this user's: connect, write these bytes, close; no check, no word.
//!   s5-instance describe <channel>
//!     The channel's pipe as Windows has it, as one JSON line (nothing is sent).
//!   s5-instance mutex <name>
//!     Setup's question: "held" (exit 0) when a program holds the mutex, "not held" (exit 1).

use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::Duration;

use s5_single_instance::client::{QUIT_WAIT, RESTART_WAIT, send_raw};
use s5_single_instance::{Channel, Heard, MutexName, Word, ask_running, ask_running_as, channel_gone, describe};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("s5-instance: {e}");
            2
        }
    };
    std::process::exit(code);
}

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn run(args: &[String]) -> std::io::Result<i32> {
    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str);
    let bad = |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidInput, what.to_owned());
    let (Some(command), Some(name)) = (args.first(), args.get(1)) else {
        return Err(bad("which command, which name?"));
    };
    match command.as_str() {
        "start" => {
            let mutex = value("--mutex").map(MutexName::new).transpose()?;
            start(&Channel::new(name)?, mutex, flag("--restarted"), flag("--quit-ignored"), flag("--end-with-input"))
        }
        "quit" => {
            let wait = value("--wait-ms").and_then(|v| v.parse().ok()).map_or(QUIT_WAIT, Duration::from_millis);
            let asked = ask_running(&Channel::new(name)?, Word::Quit, Some(wait));
            say(&format!("{asked:?}"));
            Ok(asked.quit_code())
        }
        "tell" => {
            let word = args.get(2).and_then(|w| Word::from_name(w)).ok_or_else(|| bad("tell what: show or quit?"))?;
            let other = flag("--other-user");
            let asked = ask_running_as(&Channel::new(name)?, word, None, |process| {
                !other && s5_single_instance::user::same_user(process)
            });
            say(&format!("{asked:?}"));
            Ok(0)
        }
        "send" => {
            let bytes = args.get(2).and_then(|h| from_hex(h)).ok_or_else(|| bad("send what (hex)?"))?;
            match send_raw(&Channel::new(name)?, &bytes) {
                Some(n) => say(&format!("sent, {n} bytes read")),
                None => say("no copy"),
            }
            Ok(0)
        }
        "describe" => {
            let f = describe(&Channel::new(name)?)?;
            say(&format!(
                "{{\"server_pid\":{},\"flags\":{},\"out_buffer\":{},\"in_buffer\":{},\"max_instances\":{},\"security\":\"{}\"}}",
                f.server_pid,
                f.flags,
                f.out_buffer,
                f.in_buffer,
                f.max_instances,
                f.security.replace('\\', "\\\\").replace('"', "\\\"")
            ));
            Ok(0)
        }
        "mutex" => {
            let held = s5_single_instance::mutex::held_by_any(&MutexName::new(name)?);
            say(if held { "held" } else { "not held" });
            Ok(if held { 0 } else { 1 })
        }
        _ => Err(bad("commands: start, quit, tell, send, describe, mutex")),
    }
}

fn start(
    channel: &Channel,
    mutex: Option<MutexName>,
    restarted: bool,
    quit_ignored: bool,
    end_with_input: bool,
) -> std::io::Result<i32> {
    if restarted {
        say("waiting for the old copy");
        say(if channel_gone(channel, RESTART_WAIT) { "old copy gone" } else { "still there after 15 s" });
    }
    if ask_running(channel, Word::Show, None).answered() {
        say("told the running copy");
        return Ok(0);
    }
    let (tx, rx) = mpsc::channel();
    let server = s5_single_instance::listen(channel, move |heard| {
        let _ = tx.send(heard);
    })?;
    let _held = mutex.as_ref().map(s5_single_instance::mutex::hold).transpose()?;
    say(&format!("listening {}", std::process::id()));
    if end_with_input {
        std::thread::spawn(|| {
            let mut rest = Vec::new();
            let _ = std::io::stdin().lock().read_to_end(&mut rest);
            std::process::exit(0);
        });
    }
    for heard in rx {
        let quit = heard == Heard::Word(Word::Quit);
        say(&match heard {
            Heard::Word(w) => format!("heard {}", String::from_utf8_lossy(w.bytes())),
            Heard::Other(bytes) => format!("heard other {}", to_hex(&bytes)),
            Heard::Nothing => "heard nothing".to_owned(),
        });
        if quit && !quit_ignored {
            break;
        }
    }
    say("quitting");
    server.stop();
    Ok(0)
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    text.len()
        .is_multiple_of(2)
        .then(|| (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect())
        .flatten()
}
