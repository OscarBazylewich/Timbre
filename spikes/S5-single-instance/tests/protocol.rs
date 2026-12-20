//! Spike S5's own checks, Rust against Rust: the names, the words, the channel's pipe, the same-user check, a second
//! start, `--quit`, the restart and the mutex. Test names only (names.rs): never 1.7.17's channel or mutex. A check
//! ported from tests\app\test_start.py keeps that check's name, character for character; tests\python_final.rs
//! checks the same against 1.7.17's own code. Limits are multiplied by AUTOEQSTUDIO_TIME_FACTOR.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use s5_single_instance::client::send_raw;
use s5_single_instance::names::{REAL_MUTEXES, real_channel};
use s5_single_instance::user::{same_user_pid, user_and_group};
use s5_single_instance::{
    Asked, Channel, Heard, MutexName, Word, ask_running, ask_running_as, describe, heard, listen, listen_with, mutex,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_PIPE_BUSY, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ,
    GENERIC_WRITE, HANDLE, WIN32_ERROR,
};
use windows::Win32::Security::{
    CREATE_RESTRICTED_TOKEN_FLAGS, CreateRestrictedToken, GetTokenInformation, ImpersonateLoggedOnUser, RevertToSelf,
    SID_AND_ATTRIBUTES, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_IMPERSONATE, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING};
use windows::Win32::System::Pipes::{PeekNamedPipe, WaitNamedPipeW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

const EXE: &str = env!("CARGO_BIN_EXE_s5-instance");

fn limit(seconds: f64) -> Duration {
    let factor = std::env::var("AUTOEQSTUDIO_TIME_FACTOR")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|f| f.is_finite() && *f >= 1.0)
        .unwrap_or(1.0);
    Duration::from_secs_f64(seconds * factor)
}

fn check(name: &str, ok: bool, detail: impl std::fmt::Debug) {
    assert!(ok, "FAIL {name}: {detail:?}");
}

/// A stand-in copy of the app (`s5-instance start`), ended when dropped (and when this process ends: it ends with its
/// input). Its lines are read as they come.
struct StandIn {
    child: Child,
    _input: Option<ChildStdin>,
    lines: Receiver<String>,
    seen: Vec<String>,
}

impl StandIn {
    fn start(channel: &Channel, extra: &[&str]) -> StandIn {
        let mut child = Command::new(EXE)
            .args(["start", channel.name(), "--end-with-input"])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("s5-instance starts");
        let out = child.stdout.take().expect("its output");
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let input = child.stdin.take();
        StandIn { child, _input: input, lines, seen: Vec::new() }
    }

    /// Waits for a new line that starts with `what`, keeping every line seen; false when none came in time.
    fn wait_for(&mut self, what: &str, within: Duration) -> bool {
        let until = Instant::now() + within;
        while let Ok(line) = self.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
            let hit = line.starts_with(what);
            self.seen.push(line);
            if hit {
                return true;
            }
        }
        false
    }

    fn listening(channel: &Channel, extra: &[&str]) -> StandIn {
        let mut c = StandIn::start(channel, extra);
        assert!(c.wait_for("listening", limit(10.0)), "the stand-in copy listens: {:?}", c.seen);
        c
    }

    fn running(&mut self) -> bool {
        self.child.try_wait().ok().flatten().is_none()
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `s5-instance` run to its end: (exit code, its lines, how long it took).
fn run(args: &[&str]) -> (i32, String, Duration) {
    let t = Instant::now();
    let out = Command::new(EXE).args(args).stdin(Stdio::null()).output().expect("s5-instance runs");
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).trim().to_owned(), t.elapsed())
}

/// An in-process server whose messages come through a channel.
fn server(channel: &Channel, silence: Option<Duration>) -> (s5_single_instance::Server, Receiver<Heard>) {
    let (tx, rx) = mpsc::channel();
    let send = move |h| {
        let _ = tx.send(h);
    };
    let s = match silence {
        Some(d) => listen_with(channel, d, send),
        None => listen(channel, send),
    };
    (s.expect("the server listens"), rx)
}

#[test]
fn only_test_names_reach_windows() {
    let real = real_channel();
    let refused_channels = [
        real.clone(),
        real.to_lowercase(),
        format!(r"\\.\pipe\{real}"),
        format!("{real}-test1a2b3c4d"),
        format!("{real}-test-1234567"),
        format!(r"{real}-test-abcd\efgh1"),
        "EQSwitcher-x-test-12345678".to_owned(),
    ];
    let refused: Vec<bool> = refused_channels.iter().map(|n| Channel::new(n).is_err()).collect();
    let mutexes = [REAL_MUTEXES[0], REAL_MUTEXES[1], r"Local\AutoEQStudioRunning", r"Global\AutoEQStudioRunning"];
    let mutex_refused: Vec<bool> = mutexes.iter().map(|n| MutexName::new(n).is_err()).collect();
    let fresh = Channel::random();
    check(
        "names: 1.7.17's channel and mutex (and its test copies' and test build's) are refused; test names are taken",
        refused.iter().all(|r| *r)
            && mutex_refused.iter().all(|r| *r)
            && Channel::new(fresh.name()).is_ok()
            && MutexName::new(MutexName::random().name()).is_ok(),
        (refused, mutex_refused, fresh.name()),
    );
    let path = String::from_utf16_lossy(&fresh.pipe_path());
    check(
        r"names: a channel's pipe is \\.\pipe\<name>, as Qt names a local server's",
        path == format!("\\\\.\\pipe\\{}\0", fresh.name()),
        path,
    );
}

#[test]
fn words_as_1717_hears_them() {
    let mut long_show = b"show".to_vec();
    long_show.extend([b' '; 12]);
    long_show.extend(b"junk");
    let mut late_show = vec![b' '; 13];
    late_show.extend(b"show");
    let cases: Vec<(Vec<u8>, Option<Word>)> = vec![
        (b"show".to_vec(), Some(Word::Show)),
        (b"quit".to_vec(), Some(Word::Quit)),
        (b" show\r\n".to_vec(), Some(Word::Show)),
        (b"\x0bquit\x0c\t".to_vec(), Some(Word::Quit)),
        (long_show, Some(Word::Show)),
        (late_show, None),
        (b"SHOW".to_vec(), None),
        (b"show\x00".to_vec(), None),
        (b"sh".to_vec(), None),
        (b"xxquit".to_vec(), None),
        (b"quitquit".to_vec(), None),
        (b"please quit now".to_vec(), None),
        (b"\xff\xfe junk".to_vec(), None),
        (Vec::new(), None),
    ];
    let wrong: Vec<_> = cases.iter().filter(|(m, w)| heard(m) != *w).collect();
    check(
        "words: a message's first 16 bytes, white space taken off both ends as Python's bytes.strip(), then only \
         \"show\" or \"quit\" whole",
        wrong.is_empty(),
        wrong,
    );
}

#[test]
fn the_same_user_check() {
    check(
        "start: this process runs as this user; Windows' own System process does not",
        same_user_pid(std::process::id()) && !same_user_pid(4),
        "",
    );
}

#[test]
fn a_channel_of_another_windows_user_is_not_this_app() {
    let channel = Channel::random();
    let (_server, heard) = server(&channel, None);
    let asked = ask_running_as(&channel, Word::Quit, None, |_| false);
    let got = heard.recv_timeout(limit(5.0));
    check(
        "start: a channel served by another user's program: nothing is sent and this copy starts",
        asked == Asked::OtherUser && !asked.answered() && got == Ok(Heard::Nothing),
        (asked, got),
    );
}

#[test]
fn the_pipe_is_qts() {
    let channel = Channel::random();
    let (_server, _heard) = server(&channel, None);
    let facts = describe(&channel).expect("the channel answers");
    let (user, group) = user_and_group().expect("this user's SIDs");
    check(
        "the channel's pipe: this process serves it, byte mode, no buffers, any number of instances, remote clients \
         refused, all rights for this user and nobody else (as Qt's UserAccessOption)",
        facts.server_pid == std::process::id()
            && facts.flags == 8
            && facts.out_buffer == 0
            && facts.in_buffer == 0
            && facts.max_instances == 255
            && facts.security == format!("O:{user}G:{group}D:(A;;FA;;;{user})"),
        facts,
    );
}

/// Opens the channel as a client on a thread that wears this process's identity with the user's own SID turned off
/// (a restricted token: what a program of another Windows user has, as far as the channel's rights go), or with it
/// on (the control). The Win32 error, or 0 when it opened.
fn open_without_user(channel: &Channel, user_off: bool) -> WIN32_ERROR {
    let path = channel.pipe_path();
    std::thread::spawn(move || {
        // SAFETY: plain calls on this thread's own handles; the impersonation ends before the thread does.
        unsafe {
            let mut token = HANDLE::default();
            let rights = TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_IMPERSONATE;
            OpenProcessToken(GetCurrentProcess(), rights, &mut token).expect("this process's token");
            let mut size = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), size, &mut size).expect("its user");
            let off = [SID_AND_ATTRIBUTES { Sid: (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, Attributes: 0 }];
            let mut restricted = HANDLE::default();
            let sids = if user_off { Some(&off[..]) } else { None };
            CreateRestrictedToken(token, CREATE_RESTRICTED_TOKEN_FLAGS(0), sids, None, None, &mut restricted)
                .expect("a restricted token");
            ImpersonateLoggedOnUser(restricted).expect("worn on this thread");
            let opened = CreateFileW(
                PCWSTR(path.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            );
            RevertToSelf().expect("back to this process's identity");
            let _ = CloseHandle(restricted);
            let _ = CloseHandle(token);
            match opened {
                Ok(h) => {
                    let _ = CloseHandle(h);
                    WIN32_ERROR(0)
                }
                Err(e) => WIN32_ERROR::from_error(&e).unwrap_or_default(),
            }
        }
    })
    .join()
    .expect("the thread ends")
}

#[test]
fn only_this_users_programs_open_the_channel() {
    let channel = Channel::random();
    let (_server, _heard) = server(&channel, None);
    let without = open_without_user(&channel, true);
    let with = open_without_user(&channel, false);
    check(
        "the channel's rights: a program without this user's identity can't open it (access denied); with it, it can",
        without == ERROR_ACCESS_DENIED && with == WIN32_ERROR(0),
        (without, with),
    );
}

#[test]
fn one_copy_at_a_time() {
    let channel = Channel::random();
    let mut first = StandIn::listening(&channel, &[]);
    let (code, said, _) = run(&["start", channel.name()]);
    let shown = first.wait_for("heard show", limit(5.0));
    check(
        "one copy: starting it again shows the running one and ends; the first keeps running (review 2)",
        code == 0 && said == "told the running copy" && shown && first.running(),
        (code, said, &first.seen),
    );
}

#[test]
fn odd_messages_on_the_one_copy_channel() {
    let channel = Channel::random();
    let mut copy = StandIn::listening(&channel, &[]);
    let mut long = vec![0u8; 100_000];
    long.extend(b"quit");
    let odd: [&[u8]; 5] = [b"xxquit", b"quitquit", &long, b"please quit now", b"\xff\xfe junk"];
    let sent = odd.iter().filter(|m| send_raw(&channel, m).is_some()).count();
    // (then a "show", whose answer says every message before it was heard)
    let told = ask_running(&channel, Word::Show, None);
    let shown = copy.wait_for("heard show", limit(5.0));
    let others = copy.seen.iter().filter(|l| l.starts_with("heard other")).count();
    check(
        "one copy: odd messages on the one-copy channel leave the running copy running",
        sent == 5 && told == (Asked::Told { taken: true }) && shown && others == 5 && copy.running(),
        (sent, told, &copy.seen),
    );
}

#[test]
fn quit_with_nothing_running() {
    let (code, said, took) = run(&["quit", Channel::random().name()]);
    check(
        "installer: --quit with nothing running ends at once, without an error",
        code == 0 && said == "NoCopy" && took < limit(2.0),
        (code, said, took),
    );
}

#[test]
fn quit_waits_for_the_process() {
    let channel = Channel::random();
    let mut copy = StandIn::listening(&channel, &[]);
    let (code, said, _) = run(&["quit", channel.name()]);
    let ended = !copy.running();
    check(
        "installer: --quit makes the running copy quit and waits for its process: exit code 0, the copy has ended",
        code == 0 && said == "Gone" && ended,
        (code, said, ended, &copy.seen),
    );
    let channel = Channel::random();
    let mut stays = StandIn::listening(&channel, &["--quit-ignored"]);
    let (code, said, took) = run(&["quit", channel.name(), "--wait-ms", "300"]);
    let heard_it = stays.wait_for("heard quit", limit(5.0));
    check(
        "installer: --quit ends with exit code 1 when the copy still runs after the wait",
        code == 1 && said == "StillRunning" && heard_it && stays.running() && took >= Duration::from_millis(300),
        (code, said, took, &stays.seen),
    );
}

#[test]
fn restart_waits_for_the_old_copy() {
    let channel = Channel::random();
    let mut old = StandIn::listening(&channel, &[]);
    let mut new = StandIn::start(&channel, &["--restarted"]);
    let waiting = new.wait_for("waiting for the old copy", limit(10.0));
    // (the new copy probes the old one's channel; the old one hears each probe as a client that says nothing)
    let probed = old.wait_for("heard nothing", limit(5.0));
    let not_yet = !new.seen.iter().any(|l| l.starts_with("listening"));
    let t = Instant::now();
    let (code, said, _) = run(&["quit", channel.name()]);
    let took = t.elapsed();
    let old_gone = !old.running();
    let then = new.wait_for("listening", limit(10.0));
    let order: Vec<&str> = new.seen.iter().map(String::as_str).collect();
    check(
        "restart: the copy started by a restore waits for the old one to quit, then starts (one copy at a time)",
        waiting && probed && not_yet && old_gone && then && order[..2] == ["waiting for the old copy", "old copy gone"],
        (&new.seen, &old.seen),
    );
    check(
        "restart: --quit asked while a restart waits ends as soon as the old copy has quit, saying it did (exit code \
         0), not after waiting 15 s for the channel the new copy took over",
        code == 0 && said == "Gone" && took < limit(10.0),
        (code, said, took),
    );
}

#[test]
fn the_mutex_while_the_copy_runs() {
    let channel = Channel::random();
    let name = MutexName::random();
    let before = mutex::held_by_any(&name);
    let mut copy = StandIn::listening(&channel, &["--mutex", name.name()]);
    let during = mutex::held_by_any(&name);
    let (code, said, _) = run(&["mutex", name.name()]);
    let (quit, _, _) = run(&["quit", channel.name()]);
    let after = mutex::held_by_any(&name);
    check(
        "the mutex: held while the copy runs, seen as Setup asks for it, gone when the copy ends",
        !before && during && code == 0 && said == "held" && quit == 0 && !copy.running() && !after,
        (before, during, code, said, quit, after),
    );
}

#[test]
fn the_channel_goes_when_the_copy_stops_listening() {
    let channel = Channel::random();
    let (s, _heard) = server(&channel, None);
    let while_on = describe(&channel).is_ok();
    s.stop();
    let asked = ask_running(&channel, Word::Show, None);
    check(
        "the channel goes when the copy stops listening: then nothing answers",
        while_on && asked == Asked::NoCopy && describe(&channel).is_err(),
        (while_on, asked),
    );
}

#[test]
fn many_second_starts_at_once() {
    let channel = Channel::random();
    let (_server, heard) = server(&channel, None);
    let at_once = Arc::new(Barrier::new(8));
    let starts: Vec<_> = (0..8)
        .map(|_| {
            let (c, b) = (channel.clone(), Arc::clone(&at_once));
            std::thread::spawn(move || {
                b.wait();
                ask_running(&c, Word::Show, None)
            })
        })
        .collect();
    let answers: Vec<Asked> = starts.into_iter().map(|t| t.join().expect("a start")).collect();
    let shows = (0..8).filter(|_| heard.recv_timeout(limit(5.0)) == Ok(Heard::Word(Word::Show))).count();
    check(
        "8 second starts at the same moment all reach the running copy (a busy channel is waited for): none starts a \
         copy of its own",
        answers.iter().all(|a| *a == Asked::Told { taken: true }) && shows == 8,
        (answers, shows),
    );
}

/// A program of the user's that connects to the channel and says nothing (closed when dropped). Like a client, it
/// waits for a free instance when every one is taken.
struct Silent(HANDLE);

impl Silent {
    fn connect(channel: &Channel) -> Silent {
        let path = channel.pipe_path();
        loop {
            match open_once(channel) {
                Ok(h) => return Silent(h),
                Err(e) if e == ERROR_PIPE_BUSY => {
                    // SAFETY: plain call.
                    let free = unsafe { WaitNamedPipeW(PCWSTR(path.as_ptr()), limit(2.0).as_millis() as u32) };
                    assert!(free.as_bool(), "a free instance of the channel within 2 s");
                }
                Err(e) => panic!("a program that connects and says nothing: {e:?}"),
            }
        }
    }

    /// Whether the copy has let it go: its end of the channel is closed.
    fn let_go(&self) -> bool {
        // SAFETY: plain call on the handle opened in connect.
        let peek = unsafe { PeekNamedPipe(self.0, None, 0, None, None, None) };
        matches!(peek.map_err(|e| WIN32_ERROR::from_error(&e)), Err(Some(ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED)))
    }
}

impl Drop for Silent {
    fn drop(&mut self) {
        // SAFETY: the handle opened in connect.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// One try at opening the channel as a client does (read and write, no sharing, overlapped), without waiting.
fn open_once(channel: &Channel) -> Result<HANDLE, WIN32_ERROR> {
    let path = channel.pipe_path();
    // SAFETY: plain call; the caller closes the handle.
    unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            None,
        )
    }
    .map_err(|e| WIN32_ERROR::from_error(&e).unwrap_or_default())
}

#[test]
fn a_program_that_says_nothing_holds_up_no_second_start() {
    let channel = Channel::random();
    let (_server, heard) = server(&channel, None); // (the real silence, 5 s: nothing here waits for it)
    let silent = Silent::connect(&channel);
    let told = ask_running(&channel, Word::Show, None);
    let first = heard.recv_timeout(limit(2.0));
    drop(silent);
    let then = heard.recv_timeout(limit(2.0));
    check(
        "one copy: a program that connects to the channel and says nothing holds up no second start: its \"show\" is \
         read at once and heard; the silent one is let go when it leaves",
        told == (Asked::Told { taken: true }) && first == Ok(Heard::Word(Word::Show)) && then == Ok(Heard::Nothing),
        (told, first, then),
    );
}

#[test]
fn many_programs_that_say_nothing() {
    let channel = Channel::random();
    let (_server, heard) = server(&channel, None); // (the real silence, 5 s: nothing here waits for it)
    let silent: Vec<Silent> = (0..63).map(|_| Silent::connect(&channel)).collect();
    // (62 are read, the 63rd is on the waiting instance: every instance is taken until one of them leaves)
    let busy = open_once(&channel).map(|h| drop(Silent(h)));
    let none_yet = heard.try_recv().is_err();
    drop(silent);
    let let_go = (0..63).filter(|_| heard.recv_timeout(limit(5.0)) == Ok(Heard::Nothing)).count();
    let told = ask_running(&channel, Word::Show, None);
    let shown = heard.recv_timeout(limit(5.0));
    check(
        "63 programs that connect and say nothing at once: 62 are read at once and the next waits its turn (the \
         channel is busy meanwhile, not gone); each is let go when it leaves, and a start after them is heard",
        busy == Err(ERROR_PIPE_BUSY)
            && none_yet
            && let_go == 63
            && told == (Asked::Told { taken: true })
            && shown == Ok(Heard::Word(Word::Show)),
        (busy, none_yet, let_go, told, shown),
    );
}

#[test]
fn a_silent_client_is_let_go() {
    let channel = Channel::random();
    let silence = Duration::from_millis(200);
    let (_server, heard) = server(&channel, Some(silence));
    let t = Instant::now();
    let silent = Silent::connect(&channel);
    let got = heard.recv_timeout(limit(5.0));
    let took = t.elapsed();
    let let_go = silent.let_go();
    check(
        "a client that connects and says nothing is let go after the silence, while it still holds the channel open",
        got == Ok(Heard::Nothing) && took >= silence && let_go,
        (got, took, let_go),
    );
}
