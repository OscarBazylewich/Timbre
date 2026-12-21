"""Records what Listen's sound does today, as the fixtures the Rust audio crate is checked against
(rust/audio/tests/fixtures/audio.json). Run it again after a change to ui\\audio.py:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_audio_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls ui\\audio.py's own functions without a sound card: it never asks for a
device (card_rate), never starts a stream (Engine.start), plays nothing, and writes nothing when the sound library
(sounddevice) was loaded at all. As TS-D16 asks, the sound itself is never kept, only what it measures: the RMS level
of each block, the level in each third-octave band (the same band filters are written in the Rust checks), and a few
samples.

- sounds: the music loop, the noises and the sweep at 48 and 44.1 kHz. Each is made twice: with NumPy's seeded random
  numbers (the Rust sounds have random numbers of their own, so these are checked by level and spectrum only), and
  with the fixed numbers in their place (the j-th: -1 + 2 × the fraction of j × 0.618…, as the Rust Fixed gives
  them), so the rest of each sound can be checked sample for sample.
- sections: sos_of (each filter's biquad at the card's rate, and the ones left out); sosfilt of a signal through
  them; scipy's Butterworth sections of the music and lfilter's pink-noise filter on a signal.
- gains: the level-matching gains (Same level on and off) of sets of versions at both rates.
- gains heard: the same, of the filters the card plays only (heard: the owner's decision of 2026-12-21, Same level
  counts no filter at or above 49 % of the rate, which 1.7.17 counted), as 1.7.17's engine gives them for those.
- scenarios: steps on one Engine (versions, the version chosen, Same level, the volume, the tone, the sound, Stop's
  fade and resets, blocks of many sizes) and what each render, gain, fading count and marker was.
- scenarios heard: the scenarios with a filter the card doesn't play, again with the filters it plays only.
The copy goes to the Recycle Bin at the end.
"""
import contextlib
import math
import os
import random
import sys

from fixtures_common import ROOT, app_copy, from_copy, num, write_fixture

OUT = os.path.join(ROOT, "rust", "audio", "tests", "fixtures", "audio.json")
RATE, RATE_ALSO = 48000, 44100
FIXED_STEP = 0.6180339887498949  # (the fixed numbers' step: the golden ratio's fraction, as the Rust Fixed has it)
# (third-octave bands from 25 Hz to 16 kHz, each a band-pass biquad of Q 4.32 run by lfilter: the Rust checks make
# the same filters)
BANDS = [1000 * 2 ** (k / 3) for k in range(-16, 13)]
BAND_Q = 2 ** (1 / 6) / (2 ** (1 / 3) - 1)


def exact(x):
    """A number as it is (no rounding), NaN and the infinities as words."""
    return num(x, None)


def pk(freq, gain, q, kind="PK", enabled=True):
    f = {"type": kind, "freq": freq, "gain": gain, "q": q}
    if not enabled:
        f["enabled"] = False
    return f


BOOST = [pk(1000, 6, 1)]
EQ_A = [pk(105, 6.4, 0.7, "LSQ"), pk(2000, -3, 2), pk(10000, -2.1, 0.7, "HSQ")]
EQ_B = [pk(60, 4, 0.7), pk(300, -2, 1.4), pk(3000, 3, 3), pk(7000, -4, 4), pk(12000, 2, 0.7, "HSQ")]
EQ_C = [pk(250, -6, 0.5)]
# (what sos_of leaves out: off, no frequency, no Q, at 49 % of 48 kHz; a filter of 0 dB stays as a section)
EQ_EDGES = [pk(1000, 3, 1), pk(2000, 5, 1, enabled=False), pk(0, 3, 1), pk(500, 3, 0), pk(700, 0, 1),
            pk(23520, 3, 1), pk(23519.99, 2, 2)]
EQ_HIGH = [pk(21700, 6, 1)]  # (above 49 % of 44.1 kHz, below 49 % of 48 kHz: left out of the sound, counted in level)

SECTION_CASES = [BOOST, EQ_A, EQ_B, EQ_C, EQ_EDGES, EQ_HIGH, [pk(30000, 3, 1)], [pk(21609, 3, 1), pk(21608.99, 3, 1)],
                 [pk(20, 12, 0.3, "LSQ"), pk(20000, -12, 6, "HSQ"), pk(19000, 35, 10), pk(40, -36, 0.1)]]


def heard(filters, sr):
    """The filters the card plays at this rate (sos_of leaves out one at or above 49 % of it): what Same level counts
    in the new app."""
    return [f for f in filters if not (f.get("freq") and f["freq"] >= sr * 0.49)]


def random_eqs(rnd, count):
    """EQs of 1 to 10 filters made at random (seeded), as the app's EQs have them."""
    eqs = []
    for _ in range(count):
        eq = []
        for _ in range(rnd.randint(1, 10)):
            kind = rnd.choice(["PK", "PK", "PK", "LSQ", "HSQ"])
            eq.append(pk(round(20 * 1000 ** rnd.random(), 1), round(rnd.uniform(-12, 12), 1),
                         round(rnd.uniform(0.3, 6) if kind == "PK" else rnd.uniform(0.4, 0.7), 2), kind))
        eqs.append(eq)
    return eqs


def versions(*pairs):
    return [[k, fl] for k, fl in pairs]


def times(n, *steps):
    return [list(s) for _ in range(n) for s in steps]


def scenarios(rnd):
    """Steps on one Engine each, with the rate it is made at."""
    off_sel = versions(("off", []), ("sel", BOOST))
    tone_1k = [["source", "tone"], ["tone_hz", 1000]]
    pins = [[f"pin{i}", eq] for i, eq in enumerate(random_eqs(rnd, 12))]
    many = [["off", []], ["sel", EQ_B]] + pins
    out = {
        "test_audio.py's chain": [
            ["versions", off_sel], ["volume_db", 0], ["level_match", False], *tone_1k,
            ["active", "off"], ["render", 4800, 480], ["render", 4800, 480],
            ["active", "sel"], ["render", 4800, 480], ["render", 4800, 480],
            ["level_match", True], ["gains"], ["render", 4800, 480],
            ["active", "nothing"], ["render", 4800, 480], ["render", 4800, 480], ["fading"]],
        "a changed EQ crossfades": [
            ["volume_db", 0], ["versions", off_sel], ["level_match", False], *tone_1k, ["active", "sel"],
            *times(3, ["render", 4800, 4800]),
            ["versions", versions(("off", []), ("sel", [pk(1000, 5, 1)]))], ["fading"], ["render", 480, 48], ["fading"],
            # (two changes before the next block, as a handle dragged: the one heard still fades, the other goes)
            ["versions", versions(("off", []), ("sel", [pk(1000, 4, 1)]))],
            ["versions", versions(("off", []), ("sel", [pk(1000, 3, 1)]))], ["fading"], ["render", 480, 48], ["fading"],
            # (another number of filters: the new ones start from silence; then the same filters again: no fade)
            ["versions", versions(("off", []), ("sel", EQ_A))], ["render", 480, 48],
            ["versions", versions(("off", []), ("sel", EQ_A))], ["fading"], ["render", 480, 48],
            ["versions", versions(("off", []), ("sel", EQ_B))], ["render", 480, 48],
            ["versions", versions(("off", []), ("sel", [dict(f, gain=f["gain"] / 2) for f in EQ_B]))], ["render", 480, 48],
            # (the version heard removed: it fades out)
            ["versions", versions(("off", []))], ["fading"], ["render", 480, 48], ["render", 480, 48], ["fading"]],
        "the volume glides": [
            ["versions", versions(("off", []))], *tone_1k, ["active", "off"], ["volume_db", -40],
            *times(3, ["render", 4800, 4800]), ["volume_db", 0], ["render", 4800, 200], ["volume_db", -60],
            ["render", 4800, 480], ["render", 4800, 4800]],
        "the tone": [
            ["versions", versions(("off", []))], ["volume_db", 0], ["active", "off"], ["source", "tone"],
            ["tone_hz", 440], ["marker"], *times(3, ["render", 256, 32]), ["tone_hz", 1234.5], ["marker"],
            ["render", 256, 32], ["render", 4800, 480], ["stop"], ["render", 256, 32], ["render", 1, 1],
            ["render", 333, 111], ["tone_hz", 19999], ["render", 4800, 480]],
        "the sweep and its marker": [
            ["versions", versions(("off", []), ("sel", EQ_A))], ["level_match", True], ["active", "sel"],
            ["volume_db", -6], ["source", "sweep"], ["marker"], *times(112, ["render", 4800, 4800], ["marker"])],
        "music through versions": [
            ["versions", versions(("off", []), ("sel", EQ_A), ("b", EQ_B))], ["level_match", True], ["volume_db", -10],
            ["source", "music"], ["active", "off"], ["render", 9600, 960], ["active", "sel"], ["render", 9600, 960],
            ["active", "b"], ["render", 9600, 960], ["level_match", False], ["render", 9600, 960], ["gains"],
            ["active", "off"], ["render", 4800, 4800], ["bands", 48000], ["active", "sel"], ["render", 4800, 4800],
            ["bands", 48000], ["active", "b"], ["render", 4800, 4800], ["bands", 48000]],
        "pink noise through versions": [
            ["versions", versions(("off", []), ("sel", BOOST), ("a", EQ_A))], ["volume_db", 0], ["level_match", True],
            ["source", "pink"], ["active", "off"], ["render", 4800, 4800], ["bands", 96000], ["active", "sel"],
            ["render", 4800, 4800], ["bands", 96000], ["active", "a"], ["render", 4800, 4800], ["bands", 96000],
            ["gains"]],
        "white noise through a cut": [
            ["versions", versions(("off", []), ("c", EQ_C))], ["volume_db", -3], ["source", "white"],
            ["active", "off"], ["render", 4800, 960], ["bands", 48000], ["active", "c"], ["render", 4800, 960],
            ["bands", 48000]],
        "a sound changed while playing": [
            ["versions", versions(("off", []))], ["volume_db", 0], ["active", "off"], *tone_1k, ["render", 4800, 480],
            ["source", "music"], ["render", 4800, 480], ["source", "tone"], ["render", 480, 48], ["source", "sweep"],
            ["marker"], ["render", 4800, 4800], ["marker"], ["source", "sweep"], ["marker"]],
        "Stop's fade and the next Play": [
            ["versions", off_sel], ["active", "sel"], ["source", "tone"], ["tone_hz", 500], ["render", 4800, 4800],
            ["fade_out"], ["faded"], ["render", 4800, 480], ["faded"], ["render", 4800, 4800], ["stop"], ["faded"],
            ["render", 480, 48], ["volume_db", -6], ["render", 4800, 480]],
        # (no block of 0 frames: 1.7.17's render stopped with an error on one when a version had filters)
        "blocks of every size": [
            ["versions", off_sel], ["source", "music"], ["active", "sel"], ["render", 4800, 480],
            ["active", "off"], ["render", 4800, 480], ["render", 1, 1], ["render", 7, 7],
            ["active", "sel"], ["render", 1, 1], ["render", 1000, 100], ["render", 2, 1], ["render", 513, 57]],
        "no versions, then none again": [
            ["render", 480, 48], ["source", "tone"], ["render", 480, 48], ["gains"], ["versions", versions(("off", []))],
            ["render", 480, 48], ["versions", []], ["fading"], ["render", 480, 48], ["gains"], ["fading"]],
        "fourteen versions": [
            ["versions", many], ["volume_db", 0], ["gains"], *tone_1k,
            *[s for k, _ in many for s in (["active", k], ["render", 480, 48])], ["level_match", False], ["gains"],
            ["render", 480, 48]],
    }
    out = {name: {"rate": RATE, "steps": steps} for name, steps in out.items()}
    out["at 44.1 kHz"] = {"rate": RATE_ALSO, "steps": [
        ["versions", versions(("off", []), ("hi", EQ_HIGH), ("e", EQ_EDGES))], ["gains"], ["level_match", False],
        ["gains"], ["source", "sweep"], ["active", "hi"], *times(30, ["render", 4410, 4410]), ["marker"],
        ["active", "e"], ["render", 4410, 441], ["source", "music"], ["render", 44100, 4410], ["bands", 44100]]}
    return out


# ---------------------------------------------------------------- what a sound measures

def rms(x):
    import numpy as np
    x = np.asarray(x, float)
    return float(np.sqrt(np.mean(x * x))) if len(x) else 0.0


def band_filter(fc, sr):
    """A band-pass biquad at fc (the Audio EQ Cookbook's, 0 dB at its peak), as ([b0, b1, b2], [1, a1, a2])."""
    w0 = 2 * math.pi * fc / sr
    alpha = math.sin(w0) / (2 * BAND_Q)
    a0 = 1 + alpha
    return [alpha / a0, 0.0, -alpha / a0], [1.0, -2 * math.cos(w0) / a0, (1 - alpha) / a0]


def bands(x, sr):
    """The RMS level of one ear in each third-octave band."""
    import numpy as np
    from scipy import signal
    x = np.asarray(x, float)
    return [exact(rms(signal.lfilter(*band_filter(fc, sr), x))) for fc in BANDS]


def blocks(y, block):
    """The RMS level of each block of a stereo sound: [[left, right], …]."""
    if not block:
        return []
    return [[exact(rms(y[i:i + block, 0])), exact(rms(y[i:i + block, 1]))] for i in range(0, len(y), block)]


def describe(data, sr, at=()):
    """What a stereo sound measures: its length, peak and RMS level per ear, each 0.1 s block's level, its bands, and
    the samples at some frames."""
    import numpy as np
    x = np.asarray(data, float)
    return {"frames": len(x), "peak": [exact(np.max(np.abs(x[:, ch]))) for ch in (0, 1)],
            "rms": [exact(rms(x[:, ch])) for ch in (0, 1)], "blocks": blocks(x, sr // 10),
            "bands": [bands(x[:, ch], sr) for ch in (0, 1)],
            "at": [[i, exact(x[i, 0]), exact(x[i, 1])] for i in at if i < len(x)]}


# ---------------------------------------------------------------- the fixed numbers

class FixedNumbers:
    """Stands in for NumPy's random generator in audio.noise and audio.music_loop: uniform(low, high, n) gives the
    next n numbers of the fixed order, the j-th low + (high - low) × the fraction of j × FIXED_STEP."""

    def __init__(self, seed=None):
        self.j = 0

    def uniform(self, low, high, size):
        import numpy as np
        u = (np.arange(self.j, self.j + size, dtype=float) * FIXED_STEP) % 1.0
        self.j += size
        return low + (high - low) * u


@contextlib.contextmanager
def fixed_numbers():
    import numpy as np
    real = np.random.default_rng
    np.random.default_rng = FixedNumbers
    try:
        yield
    finally:
        np.random.default_rng = real


def fixed(n):
    """The first n fixed numbers between -1 and 1."""
    return list(FixedNumbers().uniform(-1, 1, n))


# ---------------------------------------------------------------- recording

def made_sounds(audio, sr):
    """The sounds a scenario plays, as audio.py's set_source takes them: the music and noises from the fixed numbers."""
    with fixed_numbers():
        return {"tone": ("tone", None), "sweep": ("sweep", audio.sweep(sr)), "music": ("music", audio.music_loop(sr)),
                "pink": ("pink", audio.noise(sr, True)), "white": ("white", audio.noise(sr, False))}


def run(audio, sounds, steps, sr):
    """The steps on one Engine; what each step that measures something gave, in order."""
    eng = audio.Engine(sr)
    said = []
    for step in steps:
        what = step[0]
        if what == "versions":
            eng.set_versions([(k, k, fl) for k, fl in step[1]])
        elif what == "level_match":
            eng.set_level_match(step[1])
        elif what == "active":
            eng.active = step[1]
        elif what == "volume_db":
            eng.volume_db = step[1]
        elif what == "tone_hz":
            eng.tone_hz = step[1]
        elif what == "source":
            eng.set_source(*sounds[step[1]])
        elif what == "render":
            said.append(blocks(eng.render(step[1]), step[2]))
        elif what == "bands":
            y = eng.render(step[1])
            said.append([bands(y[:, 0], sr), bands(y[:, 1], sr)])
        elif what == "fade_out":  # (Stop's first part: its wait and the stream's close need a sound card)
            eng._mute, eng._muted = True, False
        elif what == "faded":
            said.append(eng._muted)
        elif what == "stop":  # (with no stream, Stop only resets)
            eng.stop()
        elif what == "marker":  # (listen.py's marker_hz while playing)
            said.append(exact(eng.tone_hz) if eng.kind == "tone" else
                        exact(eng.sweep_hz()) if eng.kind == "sweep" and eng.sweep_hz() is not None else None)
        elif what == "gains":
            said.append([[s["key"], exact(s["gain_db"])] for s in eng.slots if not s.get("fading")])
        elif what == "fading":
            said.append(sum(1 for s in eng.slots if s.get("fading")))
        else:
            raise SystemExit(f"a step the recorder doesn't know: {step}")
    return said


def record_sounds(audio):
    out = []
    for sr in (RATE, RATE_ALSO):
        music_at = range(0, 10 * sr, 9999)
        with fixed_numbers():
            fixed_made = {"music": audio.music_loop(sr), "pink": audio.noise(sr, True), "white": audio.noise(sr, False)}
        out += [{"sound": "sweep", "rate": sr, "numbers": None, **describe(audio.sweep(sr), sr, range(0, 11 * sr, 10007))},
                {"sound": "music", "rate": sr, "numbers": "fixed", **describe(fixed_made["music"], sr, music_at)},
                {"sound": "music", "rate": sr, "numbers": "random", **describe(audio.music_loop(sr), sr)}]
        if sr == RATE:
            for kind in ("pink", "white"):
                out += [{"sound": kind, "rate": sr, "numbers": "fixed",
                         **describe(fixed_made[kind], sr, range(0, 8 * sr, 7919))},
                        {"sound": kind, "rate": sr, "numbers": "random", **describe(audio.noise(sr, kind == "pink"), sr)}]
    return out


def record_filters(audio):
    import numpy as np
    from scipy import signal
    x = fixed(64)
    sections = [{"filters": fl, "rate": sr, "sos": [[exact(v) for v in row] for row in audio.sos_of(fl, sr)]}
                for fl in SECTION_CASES for sr in (RATE, RATE_ALSO)]
    runs = []
    for fl in (EQ_A, EQ_B, BOOST):
        sos = audio.sos_of(fl, RATE)
        runs.append({"filters": fl, "rate": RATE, "x": [exact(v) for v in x],
                     "y": [exact(v) for v in signal.sosfilt(sos, np.asarray(x, float))]})
    butter = [{"fc": fc, "rate": sr, "high": high,
               "sos": [exact(v) for v in signal.butter(2, fc, "high" if high else "low", fs=sr, output="sos")[0]]}
              for fc, high in ((520, False), (1900, False), (1400, True), (8000, True)) for sr in (RATE, RATE_ALSO)]
    b = [0.049922035, -0.095993537, 0.050612699, -0.004408786]
    a = [1, -2.494956002, 2.017265875, -0.522189400]
    pink = {"b": b, "a": a, "x": [exact(v) for v in x], "y": [exact(v) for v in signal.lfilter(b, a, x)]}
    band = {"x": [exact(v) for v in x], "rate": RATE,
            "y": [[exact(fc), [exact(v) for v in signal.lfilter(*band_filter(fc, RATE), x)]] for fc in BANDS[::7]]}
    return {"sections": sections, "sosfilt": runs, "butter": butter, "pink filter": pink, "band filter": band}


def gain_sets(rnd):
    sets = [versions(("off", []), ("sel", BOOST)), versions(("sel", BOOST)), versions(("off", [])),
            versions(("off", []), ("a", EQ_A), ("b", EQ_B), ("c", EQ_C)), versions(("e", EQ_EDGES), ("hi", EQ_HIGH)),
            [["off", []]] + [[f"r{i}", eq] for i, eq in enumerate(random_eqs(rnd, 6))]]
    sets += [[["off", []], ["r", eq]] for eq in random_eqs(rnd, 20)]
    return sets


def record_gains(audio, sets, keep=lambda fl, sr: fl):
    """Each set's gains at both rates, Same level on and off, of the filters keep() gives (all of them, or heard)."""
    out = []
    for vs in sets:
        for sr in (RATE, RATE_ALSO):
            for lm in (True, False):
                eng = audio.Engine(sr)
                eng.set_level_match(lm)
                eng.set_versions([(k, k, keep(fl, sr)) for k, fl in vs])
                out.append({"versions": vs, "rate": sr, "level_match": lm,
                            "gains": [[s["key"], exact(s["gain_db"])] for s in eng.slots]})
    return out


def record(app):
    from ui import audio
    from_copy(app, audio)
    rnd = random.Random(2026)
    found = {"sounds": record_sounds(audio), **record_filters(audio)}
    sets = gain_sets(rnd)
    found.update({"gains": record_gains(audio, sets), "gains heard": record_gains(audio, sets, heard),
                  "fixed step": FIXED_STEP, "bands": [exact(fc) for fc in BANDS], "band q": exact(BAND_Q)})
    found["scenarios"], found["scenarios heard"] = [], []
    for name, sc in scenarios(rnd).items():
        sounds = made_sounds(audio, sc["rate"])
        found["scenarios"].append({"name": name, "rate": sc["rate"], "steps": sc["steps"],
                                   "said": run(audio, sounds, sc["steps"], sc["rate"])})
        steps = [["versions", [[k, heard(fl, sc["rate"])] for k, fl in s[1]]] if s[0] == "versions" else s
                 for s in sc["steps"]]
        if steps != sc["steps"]:
            found["scenarios heard"].append({"name": name, "said": run(audio, sounds, steps, sc["rate"])})
    if "sounddevice" in sys.modules:
        raise SystemExit("the sound library was loaded (a sound card could have been opened): nothing recorded")
    return found


def main():
    with app_copy() as app:
        write_fixture(OUT, record(app))


if __name__ == "__main__":
    main()
