"""Spike S5's checks against 1.7.17's own code: the one-copy channel's server and client of start.py, from a copy of
the tag python-final made by rust/tools/fixtures_common.py, against the Rust stand-in app (s5-instance), both ways.
Run by tests/python_final.rs, or by hand from the project's folder:

    ".venv\\Scripts\\python.exe" -X utf8 -B spikes\\S5-single-instance\\python\\prove.py <path of s5-instance.exe>

1.7.17 is never started: start.py is only imported, in headless Python processes (QCoreApplication: no window, no tray
icon). Its server is the lines of start.main() that make it, taken from the copy's own start.py by their text and run
with a stand-in app that says "heard show" and "heard quit"; its client is start.ask_running, _server_pid and
_same_user as they are. The owner's 1.7.17 listens on the real channel and holds the real mutex, so every name here
is a test name ("AutoEQStudio-<USERNAME>-test-<16 hex>", "AutoEQStudioRunning-test-<16 hex>"), checked before
anything reaches Windows, and start.SERVER is replaced by it before any call. Each check prints "ok" or "FAIL";
the exit code is 1 when one failed.
"""
import ast
import ctypes
import json
import os
import queue
import secrets
import subprocess
import sys
import threading
import time
import types

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(HERE))), "rust", "tools")
sys.path.insert(0, TOOLS)
from fixtures_common import NO_WINDOW, Checks, app_copy, from_copy, guard  # noqa: E402

USER = os.environ.get("USERNAME", "user")
CHANNEL_PREFIX, MUTEX_PREFIX = f"AutoEQStudio-{USER}-test-", "AutoEQStudioRunning-test-"
FACTOR = max(1.0, float(os.environ.get("AUTOEQSTUDIO_TIME_FACTOR") or 1))
DONE = "All of S5's checks against python-final passed."

# start.main()'s own lines that make 1.7.17's server, and its mutex: run as start.py has them (found by their first line)
SERVER_LINES = ("server = QLocalServer()",
                "server.setSocketOptions(QLocalServer.SocketOption.UserAccessOption)",
                "QLocalServer.removeServer(SERVER)",
                "server.listen(SERVER)",
                "def other_start():",
                "def said(sock):",
                "server.newConnection.connect(other_start)")
MUTEX_LINES = ("_RUNNING = ctypes.windll.kernel32.CreateMutexW(None, False, MUTEX)",)

# messages any program of the user's could send, each in a connection of its own, to both servers; then "show", whose
# answer says that every message before it was read
FRAMES = (b"show", b"quit", b" show\r\n", b"\x0bquit\x0c\t", b"show" + b" " * 12 + b"junk", b" " * 13 + b"show",
          b"SHOW", b"show\x00", b"sh", b"xxquit", b"quitquit", b"please quit now", b"\xff\xfe junk",
          b"\x00" * 100_000 + b"quit", b"show")


def limit(seconds):
    return seconds * FACTOR


def say(line):
    print(line, flush=True)


def test_name(name, prefix):
    """The name, when it is a test name: `prefix` and 8 or more ASCII letters or digits, and none of 1.7.17's."""
    rest = name[len(prefix):] if name.startswith(prefix) else ""
    real = {f"AutoEQStudio-{USER}".lower(), "autoeqstudiorunning", "autoeqstudiorunning-test"}
    if len(rest) < 8 or not (rest.isascii() and rest.isalnum()) or name.lower() in real:
        raise SystemExit(f"S5: {name!r} is not a test name: refused")
    return name


def new_channel():
    return test_name(CHANNEL_PREFIX + secrets.token_hex(8), CHANNEL_PREFIX)


def new_mutex():
    return test_name(MUTEX_PREFIX + secrets.token_hex(8), MUTEX_PREFIX)


def lines_of_main(start, wanted):
    """The statements of the copy's start.main() whose first line is one of `wanted` (inside its blocks too), in that
    order, compiled from start.py itself. Stops when one isn't there as written: these checks must be read again."""
    path = start.__file__
    with open(path, encoding="utf-8") as fh:
        source = fh.read()
    main = next(n for n in ast.parse(source, path).body if isinstance(n, ast.FunctionDef) and n.name == "main")
    found = {}
    for node in ast.walk(main):
        if isinstance(node, ast.stmt) and node is not main:
            found.setdefault(ast.get_source_segment(source, node).splitlines()[0].strip(), node)
    missing = [w for w in wanted if w not in found]
    if missing:
        raise SystemExit(f"S5: start.py's main() no longer has {missing}: nothing checked")
    return compile(ast.Module(body=[found[w] for w in wanted], type_ignores=[]), path, "exec")


# ---- the child processes: 1.7.17's own code, headless, in the parent's copy ----

def child(app_dir, mode, name):
    sys.path.insert(0, app_dir)
    guard()  # (fixtures_common's: a registry write is refused here too)
    import start
    if not os.path.realpath(start.__file__).startswith(os.path.realpath(app_dir) + os.sep):
        raise SystemExit(f"S5: start.py came from {start.__file__}, not the copy")
    if "-test" not in start.SERVER or start.SERVER.lower() == f"AutoEQStudio-{USER}".lower():
        raise SystemExit("S5: the copy is not a test copy: nothing done")
    from PySide6.QtCore import QCoreApplication
    from PySide6.QtNetwork import QLocalServer, QLocalSocket
    qapp = QCoreApplication([sys.argv[0]])
    if mode in ("server", "server-stays", "mutex"):  # (they run until the parent closes their input)
        threading.Thread(target=lambda: (sys.stdin.buffer.read(), os._exit(0)), daemon=True).start()
    if mode == "mutex":
        exec(lines_of_main(start, MUTEX_LINES), {"ctypes": ctypes, "MUTEX": test_name(name, MUTEX_PREFIX)})
        say(f"held {os.getpid()}")
        threading.Event().wait()
    channel = start.SERVER = test_name(name, CHANNEL_PREFIX)
    if mode in ("server", "server-stays"):
        def quit_app():
            say("heard quit")
            if mode == "server":
                qapp.quit()
        app = types.SimpleNamespace(win=types.SimpleNamespace(show_front=lambda: say("heard show")), quit=quit_app)
        ns = {"QLocalServer": QLocalServer, "SERVER": channel, "app": app}
        exec(lines_of_main(start, SERVER_LINES), ns)
        say(f"listening {os.getpid()}" if ns["server"].isListening() else "couldn't listen")
        code = qapp.exec()
        say("quitting")
        # (ended here: Python's own ending waited about 1 s for the input watcher above, measured, which 1.7.17 has
        # not)
        os._exit(code)
    if mode in ("show", "quit"):  # (a second start, and the installer's --quit: start.main's calls)
        got = start.ask_running(mode.encode(), wait_gone=15 if mode == "quit" else 0.0)
        say(json.dumps({"answer": got, "exit_code": 0 if got is not False else 1}))
    elif mode == "server-of":
        sock = QLocalSocket()
        sock.connectToServer(channel)
        pid = start._server_pid(sock) if sock.waitForConnected(500) else None
        say(json.dumps({"pid": pid, "same_user": start._same_user(pid) if pid else None}))
        sock.abort()
    elif mode == "send":  # (as test_start.py's odd messages are sent)
        sent = 0
        for message in FRAMES:
            sock = QLocalSocket()
            sock.connectToServer(channel)
            if sock.waitForConnected(5000):
                sock.write(message)
                sock.waitForBytesWritten(2000)
                sent += 1
            sock.disconnectFromServer()
        say(json.dumps({"sent": sent}))
    return 0


# ---- the parent: the copy, the processes and the checks ----

class Proc:
    """A program the checks started; its lines read as they come. end(): its input closed, then ended."""

    def __init__(self, args):
        self.p = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  creationflags=NO_WINDOW, encoding="utf-8", errors="replace")
        self.lines, self.seen, self.pid = queue.Queue(), [], None
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.p.stdout:
            self.lines.put(line.rstrip("\r\n"))

    def wait_for(self, prefix, within=10.0, count=1):
        """Until `count` new lines starting with `prefix` came (each line kept in seen); False when not in time."""
        until = time.monotonic() + limit(within)
        while count > 0:
            try:
                line = self.lines.get(timeout=max(0.0, until - time.monotonic()))
            except queue.Empty:
                return False
            self.seen.append(line)
            count -= line.startswith(prefix)
        return True

    def ready(self, word="listening"):
        """Until it says it listens (or holds its mutex); its process id from that line (a Python of a venv is a
        launcher that starts the real one, so Popen's pid isn't the server's)."""
        if not self.wait_for(word, 30):
            raise SystemExit(f"S5: a program didn't start: {self.seen}")
        self.pid = int(self.seen[-1].split()[-1])
        return self

    def ended(self):
        try:
            self.p.wait(limit(5))
            return True
        except subprocess.TimeoutExpired:
            return False

    def words(self, since=0):
        return [line for line in self.seen[since:] if line in ("heard show", "heard quit")]

    def end(self):
        try:
            self.p.stdin.close()
            self.p.wait(limit(5))
        except (OSError, subprocess.TimeoutExpired):
            self.p.kill()
            self.p.wait()


def run(args):
    """A program run to its end: (exit code, its output; anything on its error output after "| ")."""
    out = subprocess.run(args, capture_output=True, encoding="utf-8", errors="replace", creationflags=NO_WINDOW,
                         timeout=limit(60), stdin=subprocess.DEVNULL)
    return out.returncode, out.stdout.strip() + (f" | {out.stderr.strip()}" if out.stderr.strip() else "")


def setup_sees(name):
    """Inno Setup's CheckForMutexes: OpenMutex with SYNCHRONIZE; True only when it opens."""
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.OpenMutexW.restype = ctypes.c_void_p
    k32.CloseHandle.argtypes = [ctypes.c_void_p]
    h = k32.OpenMutexW(0x00100000, False, test_name(name, MUTEX_PREFIX))
    if h:
        k32.CloseHandle(h)
    return bool(h)


class Silent:
    """A program of the user's that connects to a channel and says nothing, as a client opens it (read and write, no
    sharing, overlapped); closed at the end of its with block."""

    def __init__(self, name):
        self.k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        self.k32.CreateFileW.restype = ctypes.c_void_p
        self.k32.CreateFileW.argtypes = [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p,
                                         ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p]
        self.k32.CloseHandle.argtypes = [ctypes.c_void_p]
        self.h = self.k32.CreateFileW("\\\\.\\pipe\\" + test_name(name, CHANNEL_PREFIX), 0xC0000000, 0, None, 3,
                                      0x40000000, None)
        if self.h in (None, ctypes.c_void_p(-1).value):
            raise SystemExit(f"S5: a client that says nothing couldn't open {name} (error {ctypes.get_last_error()})")

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.k32.CloseHandle(self.h)


def checks(exe, app):
    import start
    from_copy(app, start)
    if "-test" not in start.SERVER or start.SERVER.lower() == f"AutoEQStudio-{USER}".lower():
        raise SystemExit("S5: the copy is not a test copy: nothing done")
    py = [sys.executable, "-X", "utf8", "-B", os.path.abspath(__file__), "--child", os.path.join(app.top, "app")]
    started = []

    def keep(proc):
        started.append(proc)
        return proc

    def python(mode, name):
        return keep(Proc(py + [mode, name]))

    def rust(*args):
        return keep(Proc([exe, "start", *args, "--end-with-input"]))

    def python_run(mode, name):
        code, out = run(py + [mode, name])
        try:
            return json.loads(out.splitlines()[-1])
        except (ValueError, IndexError):
            return {"code": code, "output": out}

    t = Checks()
    try:
        # 1.7.17's server that stays (its quit only said), and the Rust copy that stays
        qt_ch, rs_ch = new_channel(), new_channel()
        qt = python("server-stays", qt_ch).ready()
        rs = rust(rs_ch, "--quit-ignored").ready()
        code_q, out_q = run([exe, "describe", qt_ch])
        code_r, out_r = run([exe, "describe", rs_ch])
        f_qt, f_rs = json.loads(out_q), json.loads(out_r)
        t.check("the channel's pipe: the Rust client finds 1.7.17's server at \\\\.\\pipe\\<name>, and the Rust pipe is "
                "Qt's: byte mode, remote clients refused, no buffers, any number of instances, the same owner, group "
                "and rights (read back from Windows)",
                code_q == code_r == 0 and f_qt.pop("server_pid") == qt.pid and f_rs.pop("server_pid") == rs.pid
                and f_qt == f_rs and f_qt["flags"] == 8 and f_qt["max_instances"] == 255, (out_q, out_r))

        who = python_run("server-of", rs_ch)
        said = python_run("show", rs_ch)
        t.check("1.7.17's second start finds the Rust copy: its _server_pid names the Rust process, its _same_user "
                "passes, and its \"show\" is heard",
                who == {"pid": rs.pid, "same_user": True} and said == {"answer": True, "exit_code": 0}
                and rs.wait_for("heard show"), (who, said, rs.seen))

        out = run([exe, "start", qt_ch])
        t.check("the Rust second start finds 1.7.17: its \"show\" is heard there and the start ends (exit code 0)",
                out == (0, "told the running copy") and qt.wait_for("heard show"), (out, qt.seen))

        out = run([exe, "quit", qt_ch, "--wait-ms", "500"])
        t.check("the Rust --quit says 1.7.17 still runs (exit code 1) when it doesn't end within the wait",
                out == (1, "StillRunning") and qt.wait_for("heard quit") and qt.p.poll() is None, (out, qt.seen))

        before = len(qt.seen)
        other = run([exe, "tell", qt_ch, "show", "--other-user"])
        sync = run([exe, "tell", qt_ch, "show"]), run([exe, "tell", qt_ch, "quit"])
        synced = qt.wait_for("heard quit")
        t.check("another user's channel: the Rust client sends nothing to 1.7.17's server, and the start goes on",
                other == (0, "OtherUser") and synced and qt.words(before) == ["heard show", "heard quit"],
                (other, sync, qt.seen[before:]))

        acted = [f"heard {w}" for m in FRAMES if (w := m[:16].strip().decode("latin-1")) in ("show", "quit")]
        reactions = {}
        for proc, ch in ((qt, qt_ch), (rs, rs_ch)):
            before = len(proc.seen)
            sent = python_run("send", ch)
            proc.wait_for("heard show", count=acted.count("heard show"))
            reactions["1.7.17" if proc is qt else "Rust"] = (sent, proc.words(before))
        t.check("framing: each message (the words, white space around them, odd and long ones) does the same in "
                "1.7.17's server as in the Rust one: only the first 16 bytes, stripped, and only the whole word",
                reactions["1.7.17"] == reactions["Rust"] == ({"sent": len(FRAMES)}, acted), (acted, reactions))

        # a 1.7.17 that quits, asked by the Rust --quit; a Rust copy that quits, asked by 1.7.17's --quit
        qt2_ch, rs2_ch = new_channel(), new_channel()
        qt2 = python("server", qt2_ch).ready()
        rs2 = rust(rs2_ch).ready()
        began = time.monotonic()
        out = run([exe, "quit", qt2_ch])
        took = time.monotonic() - began
        t.check("the Rust --quit closes 1.7.17 and says so once its process has ended (exit code 0)",
                out == (0, "Gone") and qt2.ended() and qt2.wait_for("heard quit"), (out, qt2.seen))
        began = time.monotonic()
        said = python_run("quit", rs2_ch)
        print(f"(the Rust --quit closing 1.7.17: {took * 1000:.0f} ms; 1.7.17's --quit closing the Rust copy: "
              f"{(time.monotonic() - began) * 1000:.0f} ms, Python's own start included)")
        t.check("1.7.17's --quit (ask_running(b\"quit\", wait_gone=15)) closes the Rust copy and says so once its "
                "process has ended (exit code 0)",
                said == {"answer": True, "exit_code": 0} and rs2.ended() and rs2.wait_for("heard quit"),
                (said, rs2.seen))

        m1, m2 = new_mutex(), new_mutex()
        holder = python("mutex", m1).ready("held")
        during = run([exe, "mutex", m1])
        holder.end()
        after = run([exe, "mutex", m1])
        rs3_ch = new_channel()
        rust(rs3_ch, "--mutex", m2).ready()
        setup_during = setup_sees(m2)
        quit3 = run([exe, "quit", rs3_ch])
        setup_after = setup_sees(m2)
        t.check("the mutex: 1.7.17's own CreateMutexW line is seen by the Rust check, the Rust copy's is seen as Setup "
                "asks (OpenMutex, SYNCHRONIZE), and neither once its program has ended",
                during == (0, "held") and after == (1, "not held") and setup_during and quit3 == (0, "Gone")
                and not setup_after, (during, after, setup_during, quit3, setup_after))

        # (each "heard show" is waited for while the silent program is still connected: a second start's word not
        # read within its 500 ms is lost, though that start ends with 0 all the same)
        with Silent(rs_ch):
            said = python_run("show", rs_ch)
            rust_heard = rs.wait_for("heard show", within=1)
        with Silent(qt_ch):
            out = run([exe, "start", qt_ch])
            qt_heard = qt.wait_for("heard show", within=1)
        t.check("a program of the user's that connects and says nothing holds up no second start: 1.7.17's \"show\" "
                "is heard by the Rust copy, and the Rust one by 1.7.17, while it stays connected",
                said == {"answer": True, "exit_code": 0} and rust_heard and out == (0, "told the running copy")
                and qt_heard, (said, out, rs.seen[-3:], qt.seen[-3:]))
    finally:
        for p in started:
            p.end()
    return t


def main():
    if len(sys.argv) == 5 and sys.argv[1] == "--child":
        sys.exit(child(*sys.argv[2:]))
    exe = os.path.abspath(sys.argv[1])
    began = time.monotonic()
    with app_copy() as app:
        made = time.monotonic() - began
        t = checks(exe, app)
    print(f"(the copy made in {made:.1f} s; the checks and the clean-up {time.monotonic() - began - made:.1f} s)")
    t.end(DONE)


if __name__ == "__main__":
    main()
