# S5: one running copy beside 1.7.17, decided

Spike S5 of the move (plan 3.3, 5.3). Measured 2026-12-19 on this PC: Windows 11 Home 10.0.26300, Rust 1.100.1 with
the windows crate 0.101.0 (the version plan 1.3 gives winsys), and 1.7.17 as the tag python-final (d8313c9) has it,
under Python 3.14.7 and PySide6 / Qt 6.11.2. The owner's 1.7.17 ran the whole time on the real channel; nothing here
opened, connected to or sent anything on the real channel or mutex.

**The short answer:** the new app keeps 1.7.17's one-copy channel and mutex exactly, with no plugin. A Rust server
and client (this folder's `src\`) speak 1.7.17's protocol: 1.7.17's own server and client code accepted them both
ways in 10 checks, the Rust pipe reads back from Windows identical to Qt's, and each app's `--quit` closes the other
and waits for its process. Like Qt's, the Rust server reads every client on its own, so a program that connects and
says nothing holds up no second start (finding 7). R16 takes `src\` into winsys as it is, with the rules below.

## The S5 row, criterion by criterion

| Criterion (plan 3.3) | Answer | Shown by |
|---|---|---|
| Qt's local server name on Windows | The pipe `\\.\pipe\<name>`: Qt puts `\\.\pipe\` before the server's name. So 1.7.17 listens on `\\.\pipe\AutoEQStudio-<USERNAME>` | The Rust client found 1.7.17's server there, and 1.7.17's client found the Rust server (python_final 1, 2) |
| Its message framing | None: one write of the bare word, `show` or `quit`, no length, no line end. The server reads at most 16 bytes, takes white space off both ends as Python's `bytes.strip()` does (space, tab, CR, LF, `\x0b`, `\x0c`) and acts only on the whole word | 15 messages (words, white space around them, upper case, a NUL, half a word, 100,004 bytes) did the same in 1.7.17's server and the Rust one (python_final 6); the rule alone (protocol: words) |
| The same-user check | Client: Windows names the process that serves the pipe (GetNamedPipeServerProcessId); its token's user must be this user's, else it is not this app: nothing is sent and the start goes on. A server whose process can't be told stays trusted (1.7.17's rule). Server: the pipe's rights let only this user open it (Qt's UserAccessOption) | 1.7.17's `_server_pid` named the Rust process and its `_same_user` passed (python_final 2); a program without the user's identity got "access denied" (protocol); the System process is not this user (protocol) |
| The mutex | "AutoEQStudioRunning", made as start.py makes it (`CreateMutexW(None, False, name)`: no rights of its own, not owned, no `Local\` or `Global\`), held for the whole run. Nothing waits on it: Setup only asks whether it is there (Inno Setup 6.7.3's own help, on this PC: CheckForMutexes "Returns True if any of the mutexes ... exist", and AppMutex asks the app for `CreateMutex(NULL, FALSE, name)`, this very call; that Setup opens it with SYNCHRONIZE is from memory of Inno's source) | 1.7.17's own CreateMutexW line seen by the Rust check, the Rust copy's seen as Setup asks, neither after its program ended (python_final 9; protocol). The real Setup: X1 |
| A Rust server and client that 1.7.17's protocol accepts, with test names only | Yes, both ways, also while a program of the user's sits on the channel saying nothing | python_final 1 to 10 |
| `--quit` waits for the process | Yes: it waits on the serving process itself, up to 15 s; exit code 0 when it ended or none ran, 1 when it still runs. While a restart waits, it ends as soon as the old copy has ended (the new copy takes over the channel at once, so waiting for the channel would wait the whole 15 s) | protocol (the two restart checks); python_final 4, 7, 8 |
| A channel of another user's program is ignored | Yes: nothing is sent, the start goes on | protocol (with the user check stood in, as test_start.py does); python_final 5 against 1.7.17's server |

## How it was tried

- **The code** (`src\`): `names.rs` (the pipe's name, the words, what a message means, the spike's guard),
  `server.rs`, `client.rs`, `user.rs` (the same-user check), `mutex.rs`, `win.rs` (small helpers). `main.rs` is
  `s5-instance`, a stand-in for the new app's start: `start` (start.py's main: `--restarted`'s wait, a second start's
  "show", else listen, hold the mutex, say each thing heard, end on "quit"), `quit` (the installer's `--quit`),
  `tell`, `send`, `describe` (the pipe as Windows has it), `mutex` (Setup's question). No window, no sound.
- **The checks:** `cargo test` in this folder: `tests\protocol.rs` (17 tests, Rust against Rust, 0.4 s) and
  `tests\python_final.rs`, which runs `python\prove.py` (10 checks against 1.7.17's code, about 7 s, 1.7 s of it
  the copy). Limits are multiplied by AUTOEQSTUDIO_TIME_FACTOR. Seven checks ported from tests\app\test_start.py keep
  their names, character for character. prove.py's checks, as this file numbers them ("python_final n"):
  1 the channel's pipe (each side finds the other's; the Rust pipe is Qt's), 2 1.7.17's second start against the
  Rust copy, 3 the Rust second start against 1.7.17, 4 the Rust `--quit` against a 1.7.17 that stays (exit code 1),
  5 another user's channel, 6 framing, 7 the Rust `--quit` closing 1.7.17, 8 1.7.17's `--quit` closing the Rust
  copy, 9 the mutex both ways, 10 each app's second start against the other while a program of the user's sits on
  the channel saying nothing.
- **1.7.17's own code, never 1.7.17 itself:** prove.py makes one copy of python-final with
  rust\tools\fixtures_common.py (stand-in folders, the registry guard, the copy to the Recycle Bin after) and starts
  headless Python processes in it (QCoreApplication: no window, no tray icon, CREATE_NO_WINDOW). They import the
  copy's start.py; its server is start.main()'s own seven lines that make it (`server = QLocalServer()` to
  `server.newConnection.connect(other_start)`, the nested `other_start` and `said` included), found by their text with
  Python's ast and compiled from start.py itself, run with a stand-in app that says "heard show" and "heard quit";
  its client is `ask_running`, `_server_pid` and `_same_user` as they are; its mutex is start.main()'s CreateMutexW
  line. start.main() is never called. If start.py's lines change, prove.py stops and says so.
- **Never the real names, three walls:** (1) every function here that reaches Windows takes a `Channel` or
  `MutexName`, made only from "AutoEQStudio-<USERNAME>-test-<8 or more letters or digits>" or
  "AutoEQStudioRunning-test-<8 or more>": no name of 1.7.17's has that form (its test copies' suffix is "-test" and 8
  hex digits, no dash), and the real ones are refused by name too; (2) prove.py checks each name the same way before
  any call, and replaces start.SERVER before any call; (3) the copy is a test copy, so its own start.SERVER is already
  a test channel (checked before anything runs). The refusal is tested on the name check alone: no check hands a real
  name to code that reaches Windows.
- **The checks catch faults:** run once each with a fault put in on purpose, then taken out: Rust's
  `is_ascii_whitespace` in place of Python's strip (it leaves `\x0b` out), an extra right for everyone on the pipe,
  the client's same-user check skipped. Each failed the checks named for it, here and against 1.7.17. The spike's
  first server (one client at a time, finding 7) fails protocol's two silent-program checks and python_final 10.

## Numbers (this PC, 2026-12-19, debug build)

The checks give some; `python\measure.py` measures the rest again (about 7.5 s; Qt alone, test names only).

- **Qt 6.11.2's pipe with UserAccessOption**, read back through a client's handle: GetNamedPipeInfo flags 8 (remote
  clients refused; byte mode), buffers 0 and 0, any number of instances (255); rights in SDDL
  `O:<you>G:<your primary group>D:(A;;FA;;;<you>)`, no integrity label. **The Rust pipe reads back the same.**
  Without UserAccessOption Qt's pipe lets everyone read it (all rights for System, the Administrators and you, read
  for Everyone and anonymous logons): the option is what keeps other users out.
- **Instances:** Qt keeps 50 waiting (with its event loop stopped, 50 clients connected and the 51st found the
  channel busy); the Rust server keeps one waiting at all times and reads up to 62 clients at once (63 clients that
  said nothing made it busy).
- **Qt's client on a busy channel waits** (Windows' WaitNamedPipe, up to 5 s): with every Rust instance taken by
  those 63, Qt's client blocked 4.7 s (two runs, the same) and then connected, when the server let them go.
- **Case:** Windows compares pipe names without case (a test pipe opened by its name in lower case) and mutex names
  with it (OpenMutex of a test mutex's name in lower case: not found). So the channel doesn't depend on how
  USERNAME's letters are written, and the mutex must be written exactly "AutoEQStudioRunning".
- **Times**, whole processes, 20 runs each, median (largest), with the server that reads every client on its own:
  `s5-instance start` to listening 25 ms (29); a second start that shows the running copy 25 ms (27); `--quit` until
  the copy has ended 28 ms (29); `--quit` with nothing running 24 ms (25). With a cargo build running beside them,
  about 10 ms more each (measured with the first server). Against 1.7.17's server (prove.py): the Rust `--quit`
  35 ms; 1.7.17's `--quit` closing the Rust copy 340 ms, Python's own start included.
- **A second start while a program of the user's sits on the channel saying nothing** (a scratch script that
  reproduced finding 7, with the stand-ins and 1.7.17's code, test names; python_final 10 checks the same): the Rust
  copy heard the Rust start's "show" 0.03 s after it began and 1.7.17's start's 0.31 s after (Python's own start
  included); 1.7.17's server, the same 0.03 s and 0.29 s. The spike's first server heard neither, ever.

## What was found

1. **No buffers on either side.** Qt's pipe has none, so a write is done only when the other end has read it. A
   server must have a read waiting soon after a client connects: 1.7.17's client gives its word 500 ms
   (waitForBytesWritten); a "show" not read by then is lost when that start ends, and its `--quit` keeps the write
   waiting while it waits for the process (Qt's closing socket keeps it: from memory of Qt's code). The Rust client
   does the same, by its own code.
2. **Python's strip is not Rust's.** `bytes.strip()` takes `\x0b` too; Rust's `is_ascii_whitespace` doesn't. The
   server uses its own strip; the framing check fails with Rust's (tried).
3. **A client that connects and leaves at once** (a restart's probe, a refused same-user check) can be gone before
   the server takes it: Windows then answers ConnectNamedPipe with "the pipe is being closed" (ERROR_NO_DATA). It is
   a client that said nothing, and the instance is replaced (a check failed until this was handled).
4. **The channel's name must never go while the copy runs**: a second start that finds no pipe starts a copy of its
   own. The Rust server makes the next instance before it reads the client on the current one; its stop closes
   them all (then nothing answers: checked).
5. **The process to wait for is opened while the channel is connected.** 1.7.17 opens it after sending "quit", when
   its id could in theory be another process's; the Rust client opens it before sending. Same answers.
6. **Two starts at the same instant** can both find no copy and both start: 1.7.17 has the same gap (ask, then
   listen). Kept: it needs two starts within milliseconds.
7. **A program of the user's that connects and stays silent must hold up nothing but itself.** The spike's first
   server read one client at a time, and S5's verifier found what that did (reproduced, 2026-12-19): such a program
   held the whole server for its 5 s of silence; a second start connected at once to the spare instance, its "show"
   wasn't read within its 500 ms, and the start ended with 0 all the same, so the running copy never showed. It was
   so with the Rust second start and with 1.7.17's, while 1.7.17's server heard the same "show" at once: Qt reads
   each client on its own. The server now does too: one thread with every client's read pending at the same time, a
   new instance made for each client taken, what they say heard in the order they came. A silent program holds only
   its own instance, for up to 5 s (then it is let go). Beyond 62 at once the next clients wait their turn: a second
   start then finds the channel busy and waits (Qt's client up to 5 s, 4.7 s measured), and could start a copy of its
   own; only 63 programs of the user's own, all connected and silent at once, could do it.
8. **For X1 and X2, going back to 1.7.17 (plan 5.6):** 1.7.17's Setup sees the new app by the mutex, but its
   QuitInstalled runs `{app}\runtime\AutoEQ Studio.exe "{app}\app\start.py" --quit` only when `{app}\app\start.py`
   exists (installer.iss), and X1 removes `app\`. So 1.7.17's Setup would ask you to close the app from the tray, and
   a silent install would stop. If X1 leaves an empty `app\start.py`, 1.7.17's Setup runs the new exe with `--quit`
   (it ignores the `start.py` argument), which closes it (not tried: X1's to decide).
9. **Test builds share 1.7.17's test-build names**: base::Places gives a test build the mutex
   "AutoEQStudioRunning-test", also with AUTOEQSTUDIO_DATA set (so every e2e copy holds it), and the channel
   "-test<crc32 of "test build">" when no stand-in folder is set: the names of 1.7.17's test build. X2 wants that
   (the new test installer closes 1.7.17's test build); the e2e copies are harmless (nothing waits on the mutex).

## Rules for R16 (winsys: single instance)

1. Take `src\names.rs` (the words, `heard`, the strip, the pipe's name), `server.rs`, `client.rs`, `user.rs`,
   `mutex.rs` and `win.rs` into winsys (an `instance` module), windows 0.101.0 with the features of this Cargo.toml.
   Port `tests\protocol.rs`'s checks to winsys's tests; the seven with test_start.py's names keep them.
2. The names come from base::Places (`channel`, `mutex`), never written again in winsys: "AutoEQStudio-<USERNAME>",
   "-test" and 8 hex digits for a test copy or the test build; "AutoEQStudioRunning", "-test" for the test build,
   none for a test copy. The pipe is `\\.\pipe\` and the channel.
3. **The guard:** while base's guard is on (a test binary, or AUTOEQSTUDIO_TEST_ROOTS), winsys refuses the real
   channel and mutex: only a test copy's names ("-test" and 8 hex) or a test's own pass. Test the refusal on the name
   check alone, never by handing a real name to code that reaches Windows (the owner's 1.7.17 listens there).
4. **Server**, as `server.rs`: each instance as Qt makes it (both ways, overlapped, byte mode,
   PIPE_REJECT_REMOTE_CLIENTS, any number of instances, buffers 0, default wait 3000 ms), its rights from the
   process's token (SDDL `O:<user>G:<primary group>D:(A;;FA;;;<user>)`); the next instance made before a client is
   read; every client read on its own, as Qt's server reads them (one thread, overlapped reads all pending at once,
   at most 62: Windows waits on 64 handles at most), never one client at a time (finding 7); one read of at most 16
   bytes; Python's strip; only the whole word acts; a silent client let go after 5 s (an estimate); what clients
   say heard in the order they came; a stop event that ends it. The words go to the app's main loop (the server's
   thread touches no window). A failed listen is logged and the app runs on without a channel, as 1.7.17 does. The
   server's thread ends only when stopped: when Windows won't make a new instance, a used one is disconnected to
   wait again, or the making is tried again after 50 ms (R16 logs such failures).
5. **Client**, as `client.rs`: opened as Qt opens it (read and write, no sharing, overlapped); a busy channel waited
   for up to 5 s; the serving process's user checked before anything is sent (false when it can't be told; a
   process that can't be told, id 0, stays trusted); the bare word in one write, 500 ms for it to be read; for
   `--quit`, the process opened with SYNCHRONIZE before sending and waited for up to 15 s, else the channel probed
   every 300 ms until it goes; exit code 1 only when it still runs.
6. `--restarted`: wait up to 15 s for the old copy's channel to go (`channel_gone`: a probe every 300 ms that says
   nothing; a busy channel is waited for as Qt's connect waits), then start as usual (a copy still there is shown
   and this start ends, as 1.7.17).
7. The mutex: `mutex::hold` after the server listens, kept for the whole run; none in a test copy; `existed` may be
   logged (1.7.17 ignores it).
8. Worth trying (not tried here, as it needs the real screen): a second start calls AllowSetForegroundWindow with
   the serving process's id before "show", so the running copy may come to the front without tricks; 1.7.17 doesn't
   (its show_front is Qt's raise and activateWindow).

## Rules for G5 (the app skeleton) and W1

1. **Order in main.rs, as start.py's:** the start options are read by the app itself. `--quit` and `--uninstall`:
   no window, no Tauri, no WebView2: ask the running copy to quit and wait (15 s), then exit with its code
   (`--uninstall` then does its two steps). Else `--restarted`'s wait; then a second start asks the running copy
   to show itself and ends with 0, before the log is opened (the running copy holds app.log) and before Tauri
   starts. Then the log, the server, the mutex, the AppUserModelID, and Tauri.
2. "show" brings the main window to the front (its web view made again first if it went: T4); "quit" runs the app's
   own quit (SH-ST-21) on the main thread.
3. G5's winsys stub keeps this spike's calls (`listen`, `ask_running`, `channel_gone`, `mutex::hold`), so W1 only
   swaps the module for R16's.
4. **Until the switch, no build that would take the real names is started on this PC:** a build without test-build.txt
   and without stand-in folders (`tauri dev`, `cargo run -p autoeq-studio`) is "AutoEQStudio-<USERNAME>": it would
   ask the owner's 1.7.17 to show itself and end, and its `--quit` would close it. Suggested for G5: a debug build
   always takes a test channel and no mutex (the main session decides).
5. The e2e harness starts only test builds with stand-in folders (their own channel); none of its checks uses
   "AutoEQStudio-<USERNAME>".

## Not tried, and limits

- **Another Windows account:** none was made (that changes the PC: the owner decides whether one is made for a
  check). "Another user's program" is shown three ways: the real check says no for Windows' System process; the
  pipe's rights refuse a program whose identity has this user's SID turned off (a restricted token, on a thread of
  the test); the client's decision is shown with the check stood in, as test_start.py does.
- **An elevated copy** (run as administrator): its token has the same user, so the check passes; opening its
  process from an ordinary one wasn't tried. The new app never asks for elevation.
- **AllowSetForegroundWindow** (rule 8 for R16): needs the real screen; an owner check with W1's test build.
- **FILE_FLAG_FIRST_PIPE_INSTANCE** (closing finding 6's gap by listening first): not tried; it would also refuse
  to share the name with 1.7.17's leftover instances during a restart.
- **The real Setup** was not run: Inno Setup's help says what CheckForMutexes answers and how the app must make its
  mutex (the S5 row), but that it opens the mutex with SYNCHRONIZE is from memory of Inno's source. X1 sees it with
  the real installer on a test build. A Setup of its own made here to ask for a test mutex was not tried either:
  Windows may show its "This program might not have installed correctly" window for a setup that installs nothing
  (from memory of the Program Compatibility Assistant), and the owner's rules allow nothing on their screen.

## Changes the plan needs (for the main session)

- 1.3, windows 0.101.0 for winsys: the features Win32_Foundation, Win32_Security, Win32_Security_Authorization,
  Win32_Storage_FileSystem, Win32_System_IO, Win32_System_Pipes, Win32_System_Threading.
- 4.2, the guard: add "single instance: winsys refuses the real channel and mutex while the guard is on" (R16 rule 3).
- 5.3: add G5's rule 4 (no build with the real names is started before the switch; debug builds take test names).
- 5.6 and X1: finding 8 (1.7.17's Setup can close the new app only through `app\start.py`).
- 3.9, notes for R16, G5 and W1: this file's rules.

## Inventory lines this decides (built by R16, G5 and W1)

SH-ST-01, 02, 03, 05, 07, 09 (and SH-ST-04's names: base::Places, G1), SW-089, 090, SW-091's `--quit` and
`--restarted`, SW-172; the open questions I3 q19, I7 q5, I8 q9 (1.7.17's names kept). Not here: `--uninstall`'s
steps (SH-ST-08), `--tray`, the AppUserModelID, Qt's command line (SH-ST-14): G5 and R16.

What these checks can't show, and who shows it:
- SW-089's "the first shows its window in front": here only "heard show"; the window coming to the front (with or
  without rule 8's AllowSetForegroundWindow) is W1's, on its test build, with a look by the owner.
- SH-ST-03 with a real second Windows account, or an elevated copy: not tried (see above); the owner decides.
- SH-ST-05's "the installer looks for it" with the real Setup: X1. The test build's mutex and "test copies hold
  none" are base::Places' (G1).

## Files

- `Cargo.toml`, `Cargo.lock`, `rustfmt.toml`: the project (outside rust\; windows 0.101.0 only).
- `src\lib.rs`, `names.rs`, `server.rs`, `client.rs`, `user.rs`, `mutex.rs`, `win.rs`: the code for R16.
- `src\main.rs`: `s5-instance`, the stand-in for the checks and for trying by hand (its commands at its top).
- `tests\protocol.rs`: the Rust checks. `tests\python_final.rs` and `python\prove.py`: the checks against 1.7.17's
  code. Run: `cargo test` here (about 8 s once built; needs the main folder's `.venv`, git and PowerShell for
  prove.py).
- `python\measure.py`: the numbers above that the checks don't give (run by hand, after `cargo build`).
