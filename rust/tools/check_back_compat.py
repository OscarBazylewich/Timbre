"""Reads what the new app wrote with AutoEQ Studio 1.7.17's own readers, compares it with what the new app shows, and
saves it once more with 1.7.17's own savers: the text must be what the new app wrote. So going back to 1.7.17 loses
nothing. Run by the take-over's test (web/tests/e2e/takeover/) on its session folder, never on your folders:

    ".venv\\Scripts\\python.exe" -X utf8 -B rust\\tools\\check_back_compat.py <session> [--backup <the new app's .zip>]

<session>: an e2e test's folder, its app closed: studio\\ (your files, data\\, downloads\\), home\\, apo\\config\\,
held.json (what the new app showed) and wanted.json (what every file must hold: 1.7.17's own, with the changes that the
test made on the screens; web\\tests\\e2e\\takeover\\wanted.mts). So a value that the new app changed on its own is found
in every file, also one that no screen shows and that 1.7.17's saver would write back as it read it. 1.7.17 is the tag
python-final, taken from git into <session>\\1.7.17; it never goes online, never writes the registry and shows nothing.
A line for each check; the exit code is 1 when one is wrong.

    <installed>\\runtime\\python.exe -X utf8 -B rust\\tools\\check_back_compat.py <folder> --installed <installed> [--fill | --left]

The same for 1.7.17's installed test build, by its own Python, in the trial of both installers (check's installer
--try-back): its data is where an installed app has it, in the folder's own AppData. --fill first makes everything that
1.7.17 can leave, with its savers (record_takeover_fixtures.py's full setup); --left writes left.json, what 1.7.17 shows,
and left-files.json, every file as it is now.

A saver that writes the time now (the EQs to compare, the databases that refuse downloads) is given the file's own time.
"""
import argparse
import base64
import io
import json
import os
import sys
import tarfile
import zipfile

import fixtures_common as kit
import record_takeover_fixtures as takeover

FAULTS = []


def check(name, ok, detail=""):
    print(f"ok   {name}" if ok else f"FAIL {name}  ({detail})")
    if not ok:
        FAULTS.append(name)
    return ok


def differences(a, b, at="", out=None):
    """Where two JSON values differ, each with both values (numbers by their value: 0 is 0.0)."""
    out = [] if out is None else out
    if isinstance(a, dict) and isinstance(b, dict):
        for k in [*a, *(k for k in b if k not in a)]:
            differences(a.get(k, "(none)"), b.get(k, "(none)"), f"{at}/{k}", out)
    elif isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        for i, (x, y) in enumerate(zip(a, b)):
            differences(x, y, f"{at}/{i}", out)
    elif isinstance(a, bool) != isinstance(b, bool) or a != b:
        out.append(f"{at}: {json.dumps(a, ensure_ascii=False)[:200]} here, {json.dumps(b, ensure_ascii=False)[:200]} there")
    return out


def old_app(session, installed=None):
    """1.7.17's modules, their folders the session's: from the tag python-final, or the installed test build's."""
    top = installed or os.path.join(session, "1.7.17")
    if not os.path.isdir(top):
        with tarfile.open(fileobj=io.BytesIO(kit._git("archive", "--format=tar", kit.TAG, "app"))) as tar:
            tar.extractall(top, filter="data")
    use(session, installed)
    kit.guard()
    sys.path.insert(0, os.path.join(top, "app"))
    import net
    net.set_offline(True)
    a = takeover.App(kit.Copy(session, top, top), session)
    if installed:
        return a  # (no playback device is there: the new app's installed test build is given none either)
    # (the stand-in playback devices that the new app had: 1.7.17 forgets a removed device that Windows no longer has)
    with open(os.path.join(session, "program", "review-devices.json"), encoding="utf-8") as fh:
        there = json.load(fh)
    a.endpoints = [a.devices.Endpoint(d["guid"], d["name"], d["conn"], a.devices.ACTIVE if d["connected"]
                                      else a.devices.UNPLUGGED, True) for d in there["devices"]]
    a.playing = there["playing"]
    return a


def use(session, installed=None):
    places = takeover.places(session)
    if installed:  # (it works these two out from APPDATA and Documents)
        places.update(AUTOEQSTUDIO_ROOT=None, AUTOEQSTUDIO_DATA=None)
    else:
        takeover.make_folders(session)
    kit._set_env({**kit.stand_ins(session), **places, "TEMP": os.path.join(session, "tmp"),
                  "TMP": os.path.join(session, "tmp")})


def fill(a):
    """Everything that 1.7.17 can leave, made by the installed 1.7.17. With no hotkeys: it registers those it is given,
    and yours belong to your own AutoEQ Studio."""
    for name in ("databases.json", "squigsites.json"):
        takeover.put(os.path.join(a.paths.CACHE, name), kit._git("show", f"{kit.TAG}:tests/fixtures/db/{name}"))
    a.files_folder = a.paths.DEFAULT_FILES
    takeover.make_everything(a)
    sw = a.switcher()
    for key in ("hotkey", "onoff_hotkey"):
        sw.set(key, "")


def shown(a):
    """What 1.7.17 shows of the files, in the form of held.json."""
    h = json.loads(json.dumps(takeover.holds(a)))
    db, lists = a.databases, {}
    for url in h["lists"]:  # (each as Find has it: with the links of a database that is only looked at)
        db.refresh_now([db.find_site(url) or db.added_site(url)])
        lists[url] = [it["name"] for it in db.items()]
    line = lambda p: ("GraphicEQ" if p["graphic"] else f"{p['filters']} filter{'' if p['filters'] == 1 else 's'}") \
        + f", pre-amp {p['preamp']:g} dB" + ("  (file missing)" if p["missing"] else "")
    s = h["settings"]
    return {
        "devices": [{"key": d["key"], "shown": d["shown"], "eq": f"EQ: {d['active']}" if d["active"] else "EQ off",
                     "profiles": d["profiles"]} for d in h["devices"]],
        "profiles": {p["name"]: [line(p), ", ".join(p["used_by"]) or "–", p["source"] or ""] for p in h["profiles"]},
        "settings": {k: s[k] for k in ("notify", "offline", "hotkey", "onoff_hotkey", "onoff_matched",
                                       "profiles_matched", "graph", "listen", "picker", "make_way", "live_graph",
                                       "live_graph_place", "told_tray")},
        "features": h["features"], "linked": h["linked"], "eq_settings": h["eq_settings"], "inputs": h["inputs"],
        "rigs": h["rigs"], "history": h["history"], "listen": h["listen"], "lists": lists,
    }, h


def saved_again(a, held):
    """Each file saved once more by 1.7.17's own saver of it: {what: (its path, the saver)}."""
    text = a.textfile

    def listen():
        lists = text.read_json(a.listening.PATH, {})
        for device, one in lists.items():
            with takeover.fixed_clock(one["used"]):
                a.listening.put(device, a.listening.get(device))

    def list_only():
        for url, when in a.databases.load_refusals().items():
            with takeover.fixed_clock(when):
                a.databases._keep_refusal(url, True)

    sw = a.switcher()

    def off_and_on():
        for _ in range(2):
            sw.compare_toggle(takeover.HEADSET)

    return {
        "settings.json": (a.paths.SETTINGS, sw.save),
        "_compare.txt (Off, at the EQ's loudness)": (sw.compare_path(), off_and_on),
        "switcher.txt": (os.path.join(sw.apo.own, "switcher.txt"), sw.apply),
        "config.txt": (sw.apo.config_txt, sw.apo.install_line),
        "Make an EQ's settings": (a.settings.PATH, lambda: a.settings.save(a.settings.load())),
        "History": (a.history.PATH, lambda: a.history.remove([])),
        "the EQs to compare": (a.listening.PATH, listen),
        "where your files came from": (a.rigs.SOURCES_PATH, lambda: text.write_json(a.rigs.SOURCES_PATH,
                                                                                   a.rigs.sources(), indent=1)),
        "the online lists": (a.databases.CACHE_PATH, lambda: a.databases._save_cache(a.databases.load_cache())),
        "squig.link's list": (a.databases.DIRECTORY_PATH, lambda: text.write_json(
            a.databases.DIRECTORY_PATH, text.read_json(a.databases.DIRECTORY_PATH, {}))),
        "the databases that refuse downloads": (a.databases.LIST_ONLY_PATH, list_only),
        "the run times": (a.autoset.TIMING_PATH, lambda: text.write_json(a.autoset.TIMING_PATH,
                                                                        a.autoset._timing_factors())),
        "This PC's search": (a.library.CACHE_PATH, lambda: a.library._scan(
            [os.path.expandvars(f) for f in held["eq_settings"]["library"]["folders"]])),
    }


def every_file(session):
    """The bytes of every file of the app's places, by its path (not the web view's folder, whose files it may hold)."""
    out = {}
    for top in ("studio", "apo", "home"):
        for d, subs, names in os.walk(os.path.join(session, top)):
            subs[:] = [s for s in subs if s != "WebView2"]
            names = [n for n in names if n != "app.log"]
            out.update({os.path.relpath(os.path.join(d, n), session): bytes_of(os.path.join(d, n)) for n in names})
    return out


def bytes_of(path):
    with open(path, "rb") as fh:
        return fh.read()


def first_difference(was, now, how="saved again"):
    at = next((i for i, (x, y) in enumerate(zip(was, now)) if x != y), min(len(was), len(now)))
    return f"from byte {at}: {was[max(0, at - 40):at + 60]!r} there, {now[max(0, at - 40):at + 60]!r} {how}"


def words_of(path):
    """A .json file's name in a check's line."""
    names = {"history.json": "History", "listen.json": "the EQs to compare", "sources.json": "where your files came from",
             "databases.json": "the online lists", "squigsites.json": "squig.link's list",
             "list_only.json": "the databases that refuse downloads", "timing.json": "the run times"}
    name = os.path.basename(path)
    return names.get(name) or ("Make an EQ's settings" if path.endswith("\\eq\\settings.json") else name)


def check_wanted(a, session, was, saved):
    """Each file against wanted.json. `was`: every file now; `saved`: the new app's saved EQ, checked by itself."""
    with open(os.path.join(session, "wanted.json"), encoding="utf-8") as fh:
        wanted = json.load(fh)
    left = "what 1.7.17 left and the screens changed, and no other value is changed"
    for path, want in wanted["values"].items():
        try:  # (NaN as its word, as wanted.mts has it: no NaN is another's equal)
            here = json.loads(was[path], parse_constant=str)
        except (KeyError, ValueError) as e:
            check(f"{words_of(path)}: {left}", False, f"{path}: {e!r}")
            continue
        if path.endswith("\\databases.json"):  # (an entry's id part "h" is made from the entry, and may be left out)
            for url, one in want.items():
                for it, now in zip(one["items"], here.get(url, {}).get("items", [])):
                    if "h" in now:
                        it["h"] = a.databases.entry_base(url, it)
        found = differences(here, want)
        check(f"{words_of(path)}: {left}", not found, f"{path}: " + "; ".join(found[:6]))
    data = tuple(os.path.relpath(p, session) + "\\" for p in (a.paths.DATA, os.path.dirname(a.paths.CACHE)))
    others = {p: raw for p, raw in was.items() if p not in wanted["values"] and p not in saved
              and not p.endswith(("\\cache\\library.json", "\\switcher.txt"))  # (compared with what 1.7.17 makes, below)
              and (p.startswith(data) or not p.startswith("home\\AppData\\"))}  # (Windows' own files)
    given = {p: base64.b64decode(raw) for p, raw in wanted["bytes"].items()}
    profile = lambda p: "\\profiles\\" in p
    for which, words in ((profile, "each profile's file is, byte for byte, the EQ that you had, imported or saved"),
                         (lambda p: not profile(p), "each other file (targets, measurements, downloads, Saved EQs, "
                          "config.txt, backups, the damaged ones kept) is, byte for byte, what was left or given")):
        of = {p for p in {*others, *given} if which(p)}
        wrong = [f"{p} " + ("is gone" if p not in others else "is new" if p not in given else
                            first_difference(given[p], others[p], "here")) for p in sorted(of) if others.get(p) != given.get(p)]
        check(words, of and not wrong, "; ".join(wrong[:6]))


def check_worked_out(a, held):
    """What the new app works out from other files, worked out again by 1.7.17."""
    cfg = a.settings.load()
    analysis = a.service.call("/api/analysis", {"settings": cfg})
    values = a.service.call("/api/auto", {"settings": cfg, "analysis": analysis})["values"]
    here = {k: a.settings.get_path(cfg, k) for k in values if k not in cfg["auto"]["manual"]}
    found = differences(here, {k: values[k] for k in here})
    check(f"the {len(here)} settings that follow the measurement are those that 1.7.17 works out", here and not found,
          "; ".join(found))
    path = a.library.CACHE_PATH
    was = bytes_of(path)
    os.remove(path)
    a.library._scan([os.path.expandvars(f) for f in held["eq_settings"]["library"]["folders"]])
    found = differences(json.loads(was), json.loads(bytes_of(path)))
    takeover.put(path, was)
    check("This PC's search has the files that 1.7.17 finds when it searches anew", not found, "; ".join(found[:6]))


def check_files(a, session, held):
    was = every_file(session)
    here, all_ = shown(a)
    changed = [p for p, v in every_file(session).items() if was.get(p) != v]
    check("1.7.17 reads every file: none is damaged for it, none set aside, and none written over by being read",
          not changed and not all_["problem"], changed or all_["problem"])
    parts = [("devices", "the devices, your names for them, their EQs and the one in use"),
             ("profiles", "the profiles: name, filters, pre-amp, devices and source"),
             ("settings", "Settings, and what the screens keep"), ("features", "Features"),
             ("linked", "Equalizer APO's line"), ("eq_settings", "Make an EQ's settings"),
             ("inputs", "your targets and measurements, and those in use"), ("rigs", "each file's rig"),
             ("history", "History"), ("listen", "the EQs to compare"), ("lists", "the online lists")]
    for part, words in parts:
        if part not in held:  # (the online lists: only the e2e tests' build says them)
            continue
        found = differences(here[part], held[part])
        check(f"1.7.17 shows what the new app shows: {words}", not found, "; ".join(found[:6]))
    # (a profile's counts, as 1.7.17 counts them in its file)
    from switcher import eqfile
    sw = a.switcher()
    wrong = [p["name"] for i, p in sw.profiles().items() if not sw.profile_missing(i) and
             eqfile.read_eq(os.path.join(sw.apo.profiles, p["file"]))[1] != {k: p.get(k) for k in ("filters", "preamp", "graphic")}]
    check("each profile's file has the filters and the pre-amp that the settings say", not wrong, wrong)

    entry = max((e for e in a.history.entries() if e["saved"]), key=lambda e: e["when"])
    out = os.path.join(session, "saved again")
    name = held["saved_as"]
    a.exports.write(a.settings.load(), entry["filters"], entry["preamp"], name, out_dir=out)
    saved = {n: bytes_of(os.path.join(out, n)) for n in os.listdir(out)}
    there = {n: bytes_of(os.path.join(a.exports.OUTPUT_DIR, n)) for n in os.listdir(a.exports.OUTPUT_DIR)
             if n.startswith(a.exports.file_base(name))}
    wrong = [n for n in {*saved, *there} if saved.get(n) != there.get(n)]
    check(f"the EQ saved by the new app ({len(there)} files) is what 1.7.17 writes of the same filters",
          there and not wrong, wrong)
    check_wanted(a, session, was, {os.path.relpath(os.path.join(a.exports.OUTPUT_DIR, n), session) for n in there})
    check_worked_out(a, held)

    from ui import winsys
    program = os.path.dirname(os.path.dirname(winsys.START))
    # (the command as the new app wrote it in its stand-in registry, for 1.7.17's folder; the installed test build
    # writes none: there it is in rust\\winsys's form, autostart::command)
    run = held.get("run") or f'"{program}\\runtime\\AutoEQ Studio.exe" "{program}\\app\\start.py" --tray'
    run = run.replace(os.path.dirname(os.path.dirname(run.split('"')[1])), program)
    check("the new app's Start with Windows is on for 1.7.17 too, and another folder's isn't",
          winsys.autostart_on(run) and not winsys.autostart_on(run.replace("app\\start", "other\\start")), run)

    again = saved_again(a, held)
    # (all read before the first saver runs: 1.7.17's Off and On writes switcher.txt too)
    wrote = {path: bytes_of(path) if os.path.isfile(path) else b"" for path, _ in again.values()}
    for what, (path, save) in again.items():
        save()
        now = bytes_of(path)
        check(f"saved again by 1.7.17, {what} is byte for byte what the new app wrote", wrote[path] == now,
              "" if wrote[path] == now else f"{os.path.relpath(path, session)} {first_difference(wrote[path], now)}")


def check_backup(a, session, path):
    """1.7.17's Load a backup of the new app's .zip, on a PC with nothing on it."""
    place = os.path.join(session, "another PC")
    use(place)
    a.paths.locate()
    profiles = os.path.join(os.environ["AUTOEQSTUDIO_APO_CONFIG"], "AutoEQ Studio", "profiles")
    try:
        done = a.backup.restore(path, profiles)
    except (OSError, ValueError) as e:
        check("1.7.17 restores the new app's backup", False, e)
        return
    with zipfile.ZipFile(path) as z:
        inside = {n: z.read(n) for n in z.namelist() if n != "backup.json"}
    here = set(every_file(place).values())
    lost = [n for n, raw in inside.items() if raw not in here and n != "data/settings.json"]
    # (1.7.17 leaves out what is of the other PC: where your files were, and the files that profiles came from)
    s = json.loads(inside["data/settings.json"])
    s.pop("files_folder", None)
    for profile in s["profiles"].values():
        profile.pop("source", None)
    same = differences(json.loads(bytes_of(a.paths.SETTINGS)), s)
    check(f"1.7.17 restores the new app's backup: all of its {len(inside)} files, with nothing skipped",
          done["files"] == len(inside) and not done["skipped"] and not lost and not same,
          (done, lost, same))


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("session")
    p.add_argument("--backup")
    p.add_argument("--installed")
    p.add_argument("--fill", action="store_true")
    p.add_argument("--left", action="store_true")
    args = p.parse_args()
    session = os.path.abspath(args.session)
    installed = args.installed and os.path.abspath(args.installed)
    ours = os.path.isdir(os.path.join(session, "studio", "data")) if not installed else \
        kit._inside(installed, session) and os.path.isfile(os.path.join(installed, "app", "test-build.txt"))
    if not os.path.basename(session).startswith(("aeq-", "aeqs-")) or not ours:
        raise SystemExit(f"{session} is no test's session folder: nothing read")
    if args.fill or args.left:
        a = old_app(session, installed)
        if args.fill:
            fill(a)
        else:
            with open(os.path.join(session, "left.json"), "w", encoding="utf-8") as fh:
                json.dump(shown(a)[0], fh)
            with open(os.path.join(session, "left-files.json"), "w", encoding="utf-8") as fh:
                json.dump({p: base64.b64encode(raw).decode("ascii") for p, raw in every_file(session).items()}, fh)
        return 0
    for name in ("held.json", "wanted.json"):
        if not os.path.isfile(os.path.join(session, name)):
            raise SystemExit(f"{name} isn't in {session}: the test that writes it didn't end, so nothing is compared")
    with open(os.path.join(session, "held.json"), encoding="utf-8") as fh:
        held = json.load(fh)
    a = old_app(session, installed)
    check_files(a, session, held)
    if args.backup:
        check_backup(a, session, os.path.abspath(args.backup))
    top = installed or os.path.join(session, "1.7.17")
    for why in kit.faults(kit.Copy(session, top, top)):
        check("only 1.7.17's own files were used, and nothing outside the session was asked for", False, why)
    print(f"{len(FAULTS)} wrong" if FAULTS else "Nothing is lost going back to 1.7.17")
    return 1 if FAULTS else 0


if __name__ == "__main__":
    sys.exit(main())
