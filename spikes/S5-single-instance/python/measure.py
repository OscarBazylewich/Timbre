"""The numbers of DECISION.md that its checks don't give, measured again (about 8 s; test names only, Qt alone: no
code of the app's):

    ".venv\\Scripts\\python.exe" -X utf8 -B spikes\\S5-single-instance\\python\\measure.py <path of s5-instance.exe>

- Qt's pipe with and without UserAccessOption, read back through a client's handle (this user's SIDs shown as
  <you> and <group>), and how many instances Qt keeps waiting (clients opened while its event loop doesn't run);
- Qt's client against a Rust channel made busy by clients that say nothing (62 read at once, one more waiting);
- whether Windows compares pipe names and mutex names without case;
- the Rust stand-in's times, whole processes, 20 runs.
"""
import ctypes
import os
import secrets
import statistics
import subprocess
import sys
import time
from ctypes import wintypes

from PySide6.QtCore import QCoreApplication
from PySide6.QtNetwork import QLocalServer, QLocalSocket

USER = os.environ.get("USERNAME", "user")
PREFIX = f"AutoEQStudio-{USER}-test-"
NO_WINDOW = 0x08000000
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
adv = ctypes.WinDLL("advapi32", use_last_error=True)
k32.CreateFileW.restype = wintypes.HANDLE
k32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD,
                            wintypes.DWORD, wintypes.HANDLE]
k32.CreateNamedPipeW.restype = wintypes.HANDLE
k32.CreateNamedPipeW.argtypes = [wintypes.LPCWSTR] + [wintypes.DWORD] * 6 + [ctypes.c_void_p]
k32.GetNamedPipeInfo.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.DWORD)] * 4
k32.WaitNamedPipeW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD]
k32.CreateMutexW.restype = k32.OpenMutexW.restype = wintypes.HANDLE
k32.CreateMutexW.argtypes = [ctypes.c_void_p, wintypes.BOOL, wintypes.LPCWSTR]
k32.OpenMutexW.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.LPCWSTR]
k32.CloseHandle.argtypes = [wintypes.HANDLE]
adv.GetSecurityInfo.argtypes = [wintypes.HANDLE, ctypes.c_int, wintypes.DWORD] + [ctypes.c_void_p] * 4 + [
    ctypes.POINTER(ctypes.c_void_p)]
adv.ConvertSecurityDescriptorToStringSecurityDescriptorW.argtypes = [
    ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD, ctypes.POINTER(wintypes.LPWSTR), ctypes.c_void_p]
INVALID = (None, wintypes.HANDLE(-1).value)


def channel():
    return PREFIX + secrets.token_hex(8)


def open_pipe(name):
    assert name.startswith(PREFIX)
    return k32.CreateFileW("\\\\.\\pipe\\" + name, 0xC0000000, 0, None, 3, 0x40000000, None)


def facts(name):
    h = open_pipe(name)
    flags, out, inn, most = (wintypes.DWORD() for _ in range(4))
    k32.GetNamedPipeInfo(h, *(ctypes.byref(x) for x in (flags, out, inn, most)))
    sd, text, what = ctypes.c_void_p(), wintypes.LPWSTR(), 0x1 | 0x2 | 0x4 | 0x10  # (owner, group, rights, label)
    adv.GetSecurityInfo(h, 6, what, None, None, None, None, ctypes.byref(sd))
    adv.ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, 1, what, ctypes.byref(text), None)
    k32.CloseHandle(h)
    sddl = text.value
    owner, group = sddl.split("G:")[0][2:], sddl.split("G:")[1].split("D:")[0]
    return (f"flags {flags.value}, buffers {out.value} and {inn.value}, instances {most.value}, "
            + sddl.replace(owner, "<you>").replace(group, "<group>"))


def qt_pipe(user_only):
    name, server = channel(), QLocalServer()
    if user_only:
        server.setSocketOptions(QLocalServer.SocketOption.UserAccessOption)
    server.listen(name)
    said = facts(name)
    held = []
    while len(held) < 200 and (h := open_pipe(name)) not in INVALID:
        held.append(h)
    for h in held:
        k32.CloseHandle(h)
    server.close()
    return f"{said}; clients connected before 'busy': {len(held) + 1}"


def qt_client_on_busy(exe):
    name = channel()
    rust = subprocess.Popen([exe, "start", name, "--end-with-input"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            text=True, creationflags=NO_WINDOW)
    rust.stdout.readline()
    held = []
    while len(held) < 100:
        if (h := open_pipe(name)) not in INVALID:
            held.append(h)
        # (busy while the server makes the next instance; busy for good when none comes within 0.3 s)
        elif ctypes.get_last_error() != 231 or not k32.WaitNamedPipeW("\\\\.\\pipe\\" + name, 300):
            break
    t, sock = time.monotonic(), QLocalSocket()
    sock.connectToServer(name)
    blocked = time.monotonic() - t
    connected = sock.waitForConnected(500)
    sock.abort()
    for h in held:
        k32.CloseHandle(h)
    rust.stdin.close()
    rust.wait(10)
    return (f"{len(held)} silent clients made it busy; Qt's connectToServer blocked {blocked:.1f} s, "
            f"connected: {connected}")


def case():
    name = channel() + "Case"
    server = k32.CreateNamedPipeW("\\\\.\\pipe\\" + name, 3, 0, 255, 0, 0, 3000, None)
    client = k32.CreateFileW("\\\\.\\pipe\\" + name.lower(), 0xC0000000, 0, None, 3, 0, None)
    pipe = client not in INVALID
    mutex = "AutoEQStudioRunning-test-" + secrets.token_hex(8) + "Case"
    held = k32.CreateMutexW(None, False, mutex)
    other = k32.OpenMutexW(0x00100000, False, mutex.lower())
    for h in (client, server, other, held):
        if h not in INVALID:
            k32.CloseHandle(h)
    return f"a pipe opened by its name in lower case: {pipe}; a mutex: {bool(other)}"


def times(exe):
    rows = {"start to listening": [], "a second start that shows it": [], "--quit until it has ended": [],
            "--quit with nothing running": []}
    for _ in range(20):
        name = channel()
        t = time.perf_counter()
        copy = subprocess.Popen([exe, "start", name, "--end-with-input"], stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, text=True, creationflags=NO_WINDOW)
        copy.stdout.readline()
        rows["start to listening"].append(time.perf_counter() - t)
        for row, args in (("a second start that shows it", ["start", name]), ("--quit until it has ended", ["quit", name]),
                          ("--quit with nothing running", ["quit", name])):
            t = time.perf_counter()
            subprocess.run([exe, *args], capture_output=True, creationflags=NO_WINDOW)
            rows[row].append(time.perf_counter() - t)
        copy.wait(10)
    return "; ".join(f"{k} {statistics.median(v) * 1000:.0f} ms ({max(v) * 1000:.0f})" for k, v in rows.items())


if __name__ == "__main__":
    exe = os.path.abspath(sys.argv[1])
    app = QCoreApplication([sys.argv[0]])
    print("Qt's pipe, UserAccessOption:", qt_pipe(True))
    print("Qt's pipe, no option:", qt_pipe(False))
    print("Qt's client on a busy Rust channel:", qt_client_on_busy(exe))
    print("Case:", case())
    print("The Rust stand-in, median (largest) of 20:", times(exe))
