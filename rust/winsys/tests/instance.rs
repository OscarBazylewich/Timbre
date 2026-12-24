//! One running copy per Windows user (spike S5's checks, rebuilt for winsys; tests\app\test_start.py's channel cases
//! keep their names): the names and the guard on them, the words, the channel's pipe as Qt makes it, the same-user
//! check, a second start, `--quit`, the restart and the mutex. Test names only: the copy you run listens on the real
//! channel, which no check here can name (the guard refuses it before Windows is asked). A copy of the app is stood in
//! by a helper: this test program started again, listening as start.py's main() does. Time limits are multiplied by
//! AUTOEQSTUDIO_TIME_FACTOR.

mod common;

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use base::places::{Env, Facts, Places};
use common::*;
use testkit::checks;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_PIPE_BUSY, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ,
    GENERIC_WRITE, HANDLE, HLOCAL, LocalFree, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT, WIN32_ERROR,
};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    SDDL_REVISION_1,
};
use windows::Win32::Security::{
    CREATE_RESTRICTED_TOKEN_FLAGS, CreateRestrictedToken, DACL_SECURITY_INFORMATION, GROUP_SECURITY_INFORMATION,
    GetTokenInformation, ImpersonateLoggedOnUser, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, RevertToSelf,
    SID_AND_ATTRIBUTES, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_IMPERSONATE, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING};
use windows::Win32::System::Pipes::{PeekNamedPipe, WaitNamedPipeW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{PCWSTR, PWSTR};
use winsys::instance::client::{QUIT_WAIT, RESTART_WAIT, process_gone};
use winsys::instance::names::{self, test_channel, test_mutex, user};
use winsys::instance::user::{same_user_pid, user_and_group};
use winsys::instance::{
    Asked, Channel, Heard, MutexName, Word, ask_running, ask_running_as, channel_gone, describe, eq_switcher_quit,
    eq_switcher_running, heard, listen, listen_with, mutex, send_raw,
};

const STAND_IN: &str = "a_stand_in_copy";

/// A stand-in copy of the app: start.py's main() with these names (`--restarted`'s wait, a second start's "show",
/// else listen, hold the mutex, say what each client did, end on "quit" unless told to stay).
#[test]
#[ignore = "run by the one-copy tests: a stand-in copy of the app"]
fn a_stand_in_copy() {
    let Some(asked) = helper_asked() else { return };
    let args: Vec<&str> = asked.split('\n').collect();
    let value = |name: &str| args.iter().position(|a| *a == name).and_then(|i| args.get(i + 1)).copied();
    let flag = |name: &str| args.contains(&name);
    let channel = Channel::new(args[0]).expect("a test channel");
    if flag("--restarted") {
        say("waiting for the old copy");
        say(if channel_gone(&channel, RESTART_WAIT) { "old copy gone" } else { "still there after 15 s" });
    }
    if ask_running(&channel, Word::Show, None).answered() {
        say("told the running copy");
        return;
    }
    let (tx, rx) = mpsc::channel();
    let server = listen(&channel, move |h| {
        let _ = tx.send(h);
    })
    .expect("the stand-in listens");
    let _held = value("--mutex").map(|m| mutex::hold(&MutexName::new(m).expect("a test mutex")).expect("held"));
    say(&format!("listening {}", std::process::id()));
    for h in rx {
        let quit = h == Heard::Word(Word::Quit);
        say(&match h {
            Heard::Word(w) => format!("heard {}", String::from_utf8_lossy(w.bytes())),
            Heard::Other(bytes) => format!("heard other {}", bytes.len()),
            Heard::Nothing => "heard nothing".to_owned(),
        });
        if quit && !flag("--quit-ignored") {
            break;
        }
    }
    say("quitting");
    server.stop();
}

fn stand_in(channel: &Channel, extra: &[&str]) -> Helper {
    let what = std::iter::once(channel.name()).chain(extra.iter().copied()).collect::<Vec<_>>().join("\n");
    Helper::start(STAND_IN, &what, &[])
}

fn listening(channel: &Channel, extra: &[&str]) -> Helper {
    let mut copy = stand_in(channel, extra);
    assert!(copy.wait_for("listening", limit(10.0)), "the stand-in copy listens: {:?}", copy.seen);
    copy
}

/// An in-process server whose messages come through a channel.
fn server(channel: &Channel, silence: Option<Duration>) -> (winsys::instance::Server, Receiver<Heard>) {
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

fn this_test() -> String {
    std::thread::current().name().unwrap_or_default().to_owned()
}

#[test]
fn only_test_names_while_the_guard_is_on() {
    let mut c = checks();
    let real = format!("AutoEQStudio-{}", user());
    let refused_channels = [
        real.clone(),
        real.to_lowercase(),
        format!(r"\\.\pipe\{real}"),
        format!("{real}-test1a2b3c4"),
        format!("{real}-test1A2B3C4D"),
        format!("{real}-test-1234567"),
        format!(r"{real}-test-abcd\efgh1"),
        format!("EQSwitcher-{}", user()),
        "Anything".to_owned(),
    ];
    let refused: Vec<bool> = refused_channels.iter().map(|n| Channel::new(n).is_err()).collect();
    let mutexes = [names::MUTEX, "autoeqstudiorunning", r"Local\AutoEQStudioRunning", r"Global\AutoEQStudioRunning"];
    let mutex_refused: Vec<bool> = mutexes.iter().map(|n| MutexName::new(n).is_err()).collect();
    let eq_switcher = Channel::eq_switcher().is_err();
    // (each refusal is this test's to say: taken here, where they are expected)
    let blocked = base::guard::take_blocked(&this_test());
    let fresh = Channel::random();
    c.check(
        "names: while the tests' guard is on, the copy you run's channel and mutex (and EQ Switcher's channel) are \
         refused and recorded, before Windows is asked; test names are taken",
        refused.iter().all(|r| *r)
            && mutex_refused.iter().all(|r| *r)
            && eq_switcher
            && blocked.len() == refused_channels.len() + mutexes.len() + 1
            && blocked.iter().all(|b| b.what.contains("of the copy you run"))
            && Channel::new(fresh.name()).is_ok()
            && Channel::new(Channel::random_eq_switcher().name()).is_ok()
            && MutexName::new(MutexName::random().name()).is_ok()
            && MutexName::new(names::TEST_BUILD_MUTEX).is_ok(),
        &(refused, mutex_refused, blocked),
    );
    let path = String::from_utf16_lossy(&winsys_pipe_path(&fresh));
    c.check(
        r"names: a channel's pipe is \\.\pipe\<name>, as Qt names a local server's",
        path == format!("\\\\.\\pipe\\{}", fresh.name()),
        &path,
    );
}

/// The pipe a channel is served on, as a client opens it (describe() reaches it there).
fn winsys_pipe_path(channel: &Channel) -> Vec<u16> {
    format!(r"\\.\pipe\{}", channel.name()).encode_utf16().collect()
}

#[test]
fn each_copys_names_as_start_py_made_them() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("channels")) {
        let mut env = Env::from_pairs([("USERNAME", "Tester")]);
        for (k, v) in case.get("env").and_then(|e| e.as_dict()).expect("its variables") {
            env.set(k, text(v));
        }
        let name = text(case.get("case").unwrap());
        let test_build = name.starts_with("the test build");
        let beside = |_: &str| false;
        let places = Places::work_out(&Facts {
            env: &env,
            program: r"Q:\Programs\Timbre",
            installed: false,
            test_build,
            chosen: None,
            documents: Some(r"Q:\Documents".to_owned()),
            beside: &beside,
            old_name: false,
        });
        let channel = text(case.get("channel").unwrap());
        let mutex = case.get("mutex").and_then(|m| m.as_str());
        let as_test = test_channel(&places.channel, "Tester") && places.mutex.as_deref().is_none_or(test_mutex);
        let real =
            !env.get("AUTOEQSTUDIO_DATA").is_some() && !env.get("AUTOEQSTUDIO_APO_CONFIG").is_some() && !test_build;
        if places.channel != channel || places.mutex.as_deref() != mutex || as_test == real {
            wrong.push((name, places.channel.clone(), places.mutex.clone(), as_test));
        }
    }
    c.check(
        "names: the channel and mutex of each copy are start.py's (a copy run from its folder, test copies, the test \
         build), and winsys takes each test copy's and the test build's as test names, never the copy you run's",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn words_as_1717_hears_them() {
    let mut c = checks();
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
    c.check(
        "words: a message's first 16 bytes, white space taken off both ends as Python's bytes.strip(), then only \
         \"show\" or \"quit\" whole",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_same_user_check() {
    let mut c = checks();
    c.check(
        "start: this process runs as this user; Windows' own System process does not",
        same_user_pid(std::process::id()) && !same_user_pid(4),
        &"",
    );
}

#[test]
fn a_channel_of_another_windows_user_is_not_this_app() {
    let mut c = checks();
    let channel = Channel::random();
    let (_server, heard) = server(&channel, None);
    let asked = ask_running_as(&channel, Word::Quit, None, |_| false);
    let got = heard.recv_timeout(limit(5.0));
    c.check(
        "start: a channel served by another user's program: nothing is sent and this copy starts",
        asked == Asked::OtherUser && !asked.answered() && got == Ok(Heard::Nothing),
        &(asked, got),
    );
}

/// This SDDL text as Windows writes it back: some accounts get a short name there (this user's SID becomes "LA" for the
/// PC's built-in administrator, as on GitHub's machine).
fn as_windows_writes(sddl: &str) -> String {
    let given: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
    let what = OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    // SAFETY: plain calls; both of Windows' allocations are freed here, the text after it is copied.
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(given.as_ptr()), SDDL_REVISION_1, &mut sd, None)
            .expect("a security descriptor");
        let mut text = PWSTR::null();
        ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, SDDL_REVISION_1, what, &mut text, None)
            .expect("its text");
        let written = text.to_string().expect("plain letters");
        LocalFree(Some(HLOCAL(text.0.cast())));
        LocalFree(Some(HLOCAL(sd.0)));
        written
    }
}

#[test]
fn the_pipe_is_qts() {
    let mut c = checks();
    let channel = Channel::random();
    let (_server, _heard) = server(&channel, None);
    let facts = describe(&channel).expect("the channel answers");
    let (user, group) = user_and_group().expect("this user's SIDs");
    c.check(
        "the channel's pipe: this process serves it, byte mode, no buffers, any number of instances, remote clients \
         refused, all rights for this user and nobody else (as Qt's UserAccessOption)",
        facts.server_pid == std::process::id()
            && facts.flags == 8
            && facts.out_buffer == 0
            && facts.in_buffer == 0
            && facts.max_instances == 255
            && facts.security == as_windows_writes(&format!("O:{user}G:{group}D:(A;;FA;;;{user})")),
        &facts,
    );
}

/// Opens the channel as a client on a thread that wears this process's identity with the user's own SID turned off
/// (a restricted token: what a program of another Windows user has, as far as the channel's rights go), or with it
/// on (the control). The Win32 error, or 0 when it opened.
fn open_without_user(channel: &Channel, user_off: bool) -> WIN32_ERROR {
    let path: Vec<u16> = winsys_pipe_path(channel).into_iter().chain([0]).collect();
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
    let mut c = checks();
    let channel = Channel::random();
    let (_server, _heard) = server(&channel, None);
    let without = open_without_user(&channel, true);
    let with = open_without_user(&channel, false);
    c.check(
        "the channel's rights: a program without this user's identity can't open it (access denied); with it, it can",
        without == ERROR_ACCESS_DENIED && with == WIN32_ERROR(0),
        &(without, with),
    );
}

#[test]
fn one_copy_at_a_time() {
    let mut c = checks();
    let channel = Channel::random();
    let mut first = listening(&channel, &[]);
    let mut second = stand_in(&channel, &[]);
    let told = second.wait_for("told the running copy", limit(10.0));
    let ended = second.ended(limit(10.0));
    let shown = first.wait_for("heard show", limit(5.0));
    c.check(
        "one copy: starting it again shows the running one and ends; the first keeps running (review 2)",
        told && ended == Some(0) && shown && first.running(),
        &(&second.seen, ended, &first.seen),
    );
}

#[test]
fn odd_messages_on_the_one_copy_channel() {
    let mut c = checks();
    let channel = Channel::random();
    let mut copy = listening(&channel, &[]);
    let mut long = vec![0u8; 100_000];
    long.extend(b"quit");
    let odd: [&[u8]; 5] = [b"xxquit", b"quitquit", &long, b"please quit now", b"\xff\xfe junk"];
    let sent = odd.iter().filter(|m| send_raw(&channel, m).is_some()).count();
    // (then a "show", whose answer says every message before it was heard)
    let told = ask_running(&channel, Word::Show, None);
    let shown = copy.wait_for("heard show", limit(5.0));
    let others = copy.seen.iter().filter(|l| l.starts_with("heard other")).count();
    c.check(
        "one copy: odd messages on the one-copy channel leave the running copy running",
        sent == 5 && told == (Asked::Told { taken: true }) && shown && others == 5 && copy.running(),
        &(sent, told, &copy.seen),
    );
}

#[test]
fn quit_with_nothing_running() {
    let mut c = checks();
    let t = Instant::now();
    let asked = ask_running(&Channel::random(), Word::Quit, Some(QUIT_WAIT));
    let took = t.elapsed();
    c.check(
        "installer: --quit with nothing running ends at once, without an error",
        asked == Asked::NoCopy && asked.quit_code() == 0 && took < limit(2.0),
        &(asked, took),
    );
}

#[test]
fn quit_waits_for_the_process() {
    let mut c = checks();
    let channel = Channel::random();
    let mut copy = listening(&channel, &[]);
    let asked = ask_running(&channel, Word::Quit, Some(QUIT_WAIT));
    let ended = copy.ended(limit(5.0));
    c.check(
        "installer: --quit makes the running copy quit and waits for its process: exit code 0, the copy has ended",
        asked == Asked::Gone && asked.quit_code() == 0 && ended.is_some(),
        &(asked, ended, &copy.seen),
    );
    let channel = Channel::random();
    let mut stays = listening(&channel, &["--quit-ignored"]);
    let t = Instant::now();
    let asked = ask_running(&channel, Word::Quit, Some(Duration::from_millis(300)));
    let took = t.elapsed();
    let heard_it = stays.wait_for("heard quit", limit(5.0));
    c.check(
        "installer: --quit ends with exit code 1 when the copy still runs after the wait",
        asked == Asked::StillRunning
            && asked.quit_code() == 1
            && heard_it
            && stays.running()
            && took >= Duration::from_millis(300),
        &(asked, took, &stays.seen),
    );
}

#[test]
fn quit_s_wait_never_ends_before_its_time() {
    let mut c = checks();
    // (stand-ins for Windows' timed wait on the copy's process: one that ends at once, long before its time, then
    // keeps the rest; one that sees the process end in the rest; one Windows refuses)
    let wait = Duration::from_millis(40);
    let mut asked = Vec::new();
    let t = Instant::now();
    let runs = process_gone(wait, |ms| {
        asked.push(ms);
        if asked.len() > 1 {
            std::thread::sleep(Duration::from_millis(u64::from(ms) + 1));
        }
        WAIT_TIMEOUT
    });
    let took = t.elapsed();
    // (these two end at their second and first ask: their long wait is never spent)
    let mut ends = 0;
    let ended = process_gone(QUIT_WAIT, |_| {
        ends += 1;
        if ends == 1 { WAIT_TIMEOUT } else { WAIT_OBJECT_0 }
    });
    let mut refused = 0;
    let failed = process_gone(QUIT_WAIT, |_| {
        refused += 1;
        WAIT_FAILED
    });
    c.check(
        "installer: --quit's wait for the copy's process never ends before its time: what is left of a wait Windows \
         ended early is waited again; the process ending meanwhile counts, and a wait Windows refuses ends at once",
        !runs
            && took >= wait
            && asked.first() == Some(&40)
            && asked.is_sorted_by(|a, b| a >= b)
            && ended
            && ends == 2
            && !failed
            && refused == 1,
        &(took, asked, ends, refused),
    );
}

#[test]
fn restart_waits_for_the_old_copy() {
    let mut c = checks();
    let channel = Channel::random();
    let mut old = listening(&channel, &[]);
    let mut new = stand_in(&channel, &["--restarted"]);
    let waiting = new.wait_for("waiting for the old copy", limit(10.0));
    // (the new copy probes the old one's channel; the old one hears each probe as a client that says nothing)
    let probed = old.wait_for("heard nothing", limit(5.0));
    let not_yet = !new.seen.iter().any(|l| l.starts_with("listening"));
    let t = Instant::now();
    let asked = ask_running(&channel, Word::Quit, Some(QUIT_WAIT));
    let took = t.elapsed();
    let old_gone = old.ended(limit(5.0)).is_some();
    let then = new.wait_for("listening", limit(10.0));
    let order: Vec<&str> = new.seen.iter().map(String::as_str).collect();
    c.check(
        "restart: the copy started by a restore waits for the old one to quit, then starts (one copy at a time)",
        waiting && probed && not_yet && old_gone && then && order[..2] == ["waiting for the old copy", "old copy gone"],
        &(&new.seen, &old.seen),
    );
    c.check(
        "restart: --quit asked while a restart waits ends as soon as the old copy has quit, saying it did (exit code \
         0), not after waiting 15 s for the channel the new copy took over",
        asked == Asked::Gone && asked.quit_code() == 0 && took < limit(10.0),
        &(asked, took),
    );
}

#[test]
fn the_mutex_while_the_copy_runs() {
    let mut c = checks();
    let channel = Channel::random();
    let name = MutexName::random();
    let before = mutex::held_by_any(&name);
    let mut copy = listening(&channel, &["--mutex", name.name()]);
    let during = mutex::held_by_any(&name);
    let asked = ask_running(&channel, Word::Quit, Some(QUIT_WAIT));
    let ended = copy.ended(limit(5.0));
    let after = mutex::held_by_any(&name);
    let held_here = mutex::hold(&name).expect("held by this test");
    c.check(
        "the mutex: held while the copy runs, seen as Setup asks for it, gone when the copy ends",
        !before && during && asked == Asked::Gone && ended.is_some() && !after && !held_here.existed,
        &(before, during, asked, ended, after),
    );
}

#[test]
fn the_channel_goes_when_the_copy_stops_listening() {
    let mut c = checks();
    let channel = Channel::random();
    let (s, _heard) = server(&channel, None);
    let while_on = describe(&channel).is_ok();
    s.stop();
    let asked = ask_running(&channel, Word::Show, None);
    c.check(
        "the channel goes when the copy stops listening: then nothing answers",
        while_on && asked == Asked::NoCopy && describe(&channel).is_err(),
        &(while_on, asked),
    );
}

#[test]
fn many_second_starts_at_once() {
    let mut c = checks();
    let channel = Channel::random();
    let (_server, heard) = server(&channel, None);
    let at_once = Arc::new(Barrier::new(8));
    let starts: Vec<_> = (0..8)
        .map(|_| {
            let (ch, b) = (channel.clone(), Arc::clone(&at_once));
            std::thread::spawn(move || {
                b.wait();
                ask_running(&ch, Word::Show, None)
            })
        })
        .collect();
    let answers: Vec<Asked> = starts.into_iter().map(|t| t.join().expect("a start")).collect();
    let shows = (0..8).filter(|_| heard.recv_timeout(limit(5.0)) == Ok(Heard::Word(Word::Show))).count();
    c.check(
        "8 second starts at the same moment all reach the running copy (a busy channel is waited for): none starts a \
         copy of its own",
        answers.iter().all(|a| *a == Asked::Told { taken: true }) && shows == 8,
        &(answers, shows),
    );
}

/// A program of the user's that connects to the channel and says nothing (closed when dropped). Like a client, it
/// waits for a free instance when every one is taken.
struct Silent(HANDLE);

impl Silent {
    fn connect(channel: &Channel) -> Silent {
        let path: Vec<u16> = winsys_pipe_path(channel).into_iter().chain([0]).collect();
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
    let path: Vec<u16> = winsys_pipe_path(channel).into_iter().chain([0]).collect();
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
    let mut c = checks();
    let channel = Channel::random();
    let (_server, heard) = server(&channel, None); // (the real silence, 5 s: nothing here waits for it)
    let silent = Silent::connect(&channel);
    let told = ask_running(&channel, Word::Show, None);
    let first = heard.recv_timeout(limit(2.0));
    drop(silent);
    let then = heard.recv_timeout(limit(2.0));
    c.check(
        "one copy: a program that connects to the channel and says nothing holds up no second start: its \"show\" is \
         read at once and heard; the silent one is let go when it leaves",
        told == (Asked::Told { taken: true }) && first == Ok(Heard::Word(Word::Show)) && then == Ok(Heard::Nothing),
        &(told, first, then),
    );
}

#[test]
fn many_programs_that_say_nothing() {
    let mut c = checks();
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
    c.check(
        "63 programs that connect and say nothing at once: 62 are read at once and the next waits its turn (the \
         channel is busy meanwhile, not gone); each is let go when it leaves, and a start after them is heard",
        busy == Err(ERROR_PIPE_BUSY)
            && none_yet
            && let_go == 63
            && told == (Asked::Told { taken: true })
            && shown == Ok(Heard::Word(Word::Show)),
        &(busy, none_yet, let_go, told, shown),
    );
}

#[test]
fn a_silent_client_is_let_go() {
    let mut c = checks();
    let channel = Channel::random();
    let silence = Duration::from_millis(200);
    let (_server, heard) = server(&channel, Some(silence));
    let t = Instant::now();
    let silent = Silent::connect(&channel);
    let got = heard.recv_timeout(limit(5.0));
    let took = t.elapsed();
    let let_go = silent.let_go();
    c.check(
        "a client that connects and says nothing is let go after the silence, while it still holds the channel open",
        got == Ok(Heard::Nothing) && took >= silence && let_go,
        &(got, took, let_go),
    );
}

#[test]
fn eq_switcher_is_asked_whether_it_runs_and_to_quit() {
    let mut c = checks();
    let channel = Channel::random_eq_switcher();
    let none = (eq_switcher_running(&channel), eq_switcher_quit(&channel, Duration::from_secs(2)));
    let mut stays = listening(&channel, &["--quit-ignored"]);
    let runs = eq_switcher_running(&channel);
    let t = Instant::now();
    let still = eq_switcher_quit(&channel, Duration::from_millis(300));
    let took = t.elapsed();
    let heard_quit = stays.wait_for("heard quit", limit(5.0));
    drop(stays);
    let channel = Channel::random_eq_switcher();
    let mut quits = listening(&channel, &[]);
    let gone = eq_switcher_quit(&channel, Duration::from_secs(2));
    let ended = quits.ended(limit(5.0));
    c.check(
        "Set up: EQ Switcher's channel asked whether it runs (none: no; running: yes), and asked to quit: true when it \
         has ended or none ran, false when it still runs after the wait",
        none == (false, true)
            && runs
            && !still
            && took >= Duration::from_millis(300)
            && heard_quit
            && gone
            && ended.is_some(),
        &(none, runs, still, took, gone, ended),
    );
}
