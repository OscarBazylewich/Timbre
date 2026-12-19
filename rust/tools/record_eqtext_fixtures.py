"""Records what the app does today with EQ text, as the fixtures the Rust eqtext crate is checked against
(rust/eqtext/tests/fixtures/eqtext.json). Run it again after a change to apoline.py, eq\\eqtext.py,
switcher\\eqfile.py, switcher\\level.py or Listen's levels (ui\\audio.py):

    ".venv\\Scripts\\python.exe" rust\\tools\\record_eqtext_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions:
- apoline: parse, centre, shelf_s, coefficients and gain_db of chosen Filter lines and of lines made at random
  (seeded), with the errors they raise;
- eq.eqtext: filter_line, plain_line and read of those lines and of whole texts (Equalizer APO's, Room EQ Wizard's
  export, Peace presets), at 48 and 44.1 kHz; engines.filter_db of each form of a Filter line on the test's grid (the
  dB the app draws for it); settings.UI_LIMITS of the filter editor;
- switcher.eqfile: summary of texts and of the tests' stand-in EQ files, and name_from_file of odd names;
- switcher.level: the loudness of EQ texts (and the errors it raises), its 241 frequencies and their A-weights;
  ui.audio.levels: Listen's measure of EQs as the app's filters;
- Python's own rules these depend on: float(), round(), format(x, "g"), str.splitlines(), sum() of floats, x ** 2
  and 10 ** x (the C library's pow), and the classes \\s, \\d and \\w of its regular expressions over every character.
Numbers are kept as they are (NaN and the infinities as words), so the Rust checks can ask for the same bits; an
error is kept as {"raises": its type's name}. The copy goes to the Recycle Bin at the end.
"""
import math
import os
import random
import re
import string

from fixtures_common import ROOT, app_copy, from_copy, num, write_fixture

OUT = os.path.join(ROOT, "rust", "eqtext", "tests", "fixtures", "eqtext.json")
FS_ALSO = 44100  # (a second sample rate: a width in octaves, a filter near the top, Listen's card)
GAIN_AT = (20, 100, 1000, 10000, 20000)  # (where each filter's gain_db is recorded)
FUZZ_LINES, FUZZ_TEXTS = 600, 100


def exact(x):
    """A number as it is (no rounding), NaN and the infinities as words."""
    return num(x, None)


def attempt(fn):
    """fn()'s answer, or {"raises": the error's type} when it raises."""
    try:
        return fn()
    except Exception as e:  # noqa: BLE001 - (every error is recorded, by its type)
        return {"raises": type(e).__name__}


def enc(value):
    """A result with its floats kept exactly (tuples as lists)."""
    if isinstance(value, float):
        return exact(value)
    if isinstance(value, (list, tuple)):
        return [enc(v) for v in value]
    if isinstance(value, dict):
        return {k: enc(v) for k, v in value.items()}
    return value


# ---------------------------------------------------------------- inputs

# (the test's own lines, tests\eq\test_eqtext.py: each form of a Filter line)
FORMS = ["ON PK Fc 1000 Hz Gain 4 dB Q 1.4", "ON PEQ Fc 250 Hz Gain -3 dB Q 0.8",
         "ON  Modal    Fc   63.00 Hz  Gain  -6.00 dB  Q  3.500  T60 target   300 ms",
         "ON PK Fc 3000 Hz Gain -2 dB BW Oct 1", "ON PK Fc 12000 Hz Gain 5 dB BW Oct 0.5", "ON LS Fc 100 Hz Gain 5 dB",
         "ON HS Fc 8000 Hz Gain -3 dB", "ON LS Fc 120 Hz Gain 6 dB Q 0.707",
         "ON  HS Q     Fc   6000 Hz  Gain   4.00 dB Q  0.900", "ON LSC Fc 105 Hz Gain 6.4 dB Q 0.7",
         "ON HSC 12 dB Fc 10000 Hz Gain -2.1 dB", "ON LSC 12 dB Fc 100 Hz Gain 4 dB Q 0.7",
         "ON  LS 6dB   Fc   200.0 Hz  Gain   4.00 dB", "ON  HS 12dB  Fc   4000 Hz  Gain  -5.00 dB",
         "ON LS12dB Fc 80 Hz Gain 3 dB", "ON PK Fc 50,0 Hz Gain -10,0 dB Q 2,5", "ON PK Fc 8.000 Hz Gain 2 dB Q 2"]

# Filter lines (the text after "Filter N:") of every kind APO reads, its defaults and its odd spellings
LINES = FORMS + [
    "ON LP Fc 18000 Hz", "ON  HP1      Fc   25.00 Hz", "ON  Notch    Fc   60.00 Hz", "ON  All pass  Fc   1000 Hz  Q  0.707",
    "ON  None", "OFF HP Fc 30 Hz", "ON PK Fc 100 Hz Gain 3 dB", "ON IIR Order 2 Coefficients 1 0 0 1 0 0",
    "ON LPQ Fc 5000 Hz Q 2", "ON HPQ Fc 50 Hz Q 0.5", "ON LP1 Fc 100 Hz", "ON HP2 Fc 100 Hz", "ON BP Fc 1000 Hz",
    "ON BP Fc 1000 Hz Gain 6 dB Q 3", "ON BP Fc 1000 Hz BW Oct 2", "ON NO Fc 60 Hz", "ON NO Fc 60 Hz Q 5", "ON AP Fc 1000 Hz",
    "ON AP Fc 1000 Hz Q 0.7", "ON AP Fc 1000 Hz BW Oct 1", "OFF PK Fc 1000 Hz Gain 2 dB Q 1", "OFF LS Fc 100 Hz Gain 3 dB",
    "OFF LP Fc 100 Hz", "OFF XYZ Fc 1 Hz", "ON XYZ Fc 1 Hz", "ON  L-T      Fc   40.00 Hz  Q   0.90 Fp 25 Qp 0.60",
    "on pk fc 100 hz gain 3 db q 1", "On Pk Fc 100 HZ Gain 3 DB Q 1", "ON PK", "PK Fc 100 Hz Gain 3 dB Q 1", "ON",
    "", "ON PK Fc Hz Gain 3 dB Q 1", "ON PK Fc 0 Hz Gain 3 dB Q 1", "ON PK Fc -100 Hz Gain 3 dB Q 1",
    "ON PK Fc 100 Hz Gain dB Q 1", "ON PK Fc 100 Hz Gain 3 dB Q 0", "ON PK Fc 100 Hz Gain 3 dB Q -1",
    "ON PK Fc 100 Hz Gain 3 dB Q x", "ON PK Fc 100 Hz Gain 3 dB BW Oct 0", "ON PK Fc 100 Hz Gain 3 dB Q 2 BW Oct 1",
    "ON LS Fc 100 Hz Gain 3 dB BW Oct 1", "ON LS 6 dB Fc 100 Hz Gain 3 dB Q 0.7", "ON LS -6 dB Fc 100 Hz Gain 3 dB",
    "ON LS 0 dB Fc 100 Hz Gain 3 dB", "ON LS Fc 100 Hz Gain 0 dB", "ON LS Fc 100 Hz Gain -0 dB Q 0.7",
    "ON LS Fc 100 Hz Gain 3 dB Q 5", "ON HS Fc 10000 Hz Gain 3 dB Q 5", "ON LS Fc 100 Hz Gain 30 dB Q 3",
    "ON LS 48 dB Fc 100 Hz Gain 3 dB", "ON HS 48 dB Fc 100 Hz Gain 30 dB", "ON PK Fc 8.000,5 Hz Gain 1 dB Q 1",
    "ON PK Fc 1.000 Hz Gain 1 dB Q 1", "ON PK Fc 10.000 Hz Gain 1 dB Q 1", "ON PK Fc 1.0e3 Hz Gain 1 dB Q 1",
    "ON PK Fc 2.500 Hz Gain 1 dB Q 1", "ON PK Fc 8.0000 Hz Gain 1 dB Q 1", "ON PK Fc 1,000 Hz Gain 1 dB Q 1",
    "ON PK Fc\u00a0100\u00a0Hz Gain 1 dB Q 1", "ON PK Fc 1\u00a000 Hz Gain 1 dB Q 1", "ON PK Fc \u00a0 Hz Gain 1 dB Q 1",
    "ON PK Fc 1 2 Hz Fc 300 Hz Gain 1 dB Q 1", "ON PK Fc100Hz Gain1dB Q1", "ON PK Fc 100 H z Gain 1 dB Q 1",
    "ON PK Fc 100 Hz Ga\u0131n 3 dB Q 1", "ON PK Fc 100 Hz GA\u0130N 3 dB Q 1", "ON P\u212a Fc 100 Hz Gain 3 dB Q 1",
    "ON L\u017f Fc 100 Hz Gain 3 dB Q 1", "ON \u0131S Fc 100 Hz Gain 3 dB Q 1", "ON\u3000PK\u3000Fc\u3000100\u3000Hz Gain 1 dB Q 1",
    "ON PK\u0661 Fc 100 Hz Gain 1 dB Q 1", "ON LS\u0661\u0662dB Fc 100 Hz Gain 1 dB", "ON PK Fc 100 Hz Gain 1e308 dB Q 1",
    "ON PK Fc 100 Hz Gain 1e400 dB Q 1", "ON LS Fc 100 Hz Gain 1e308 dB Q 0.7", "ON LS Fc 100 Hz Gain 1e-300 dB Q 0.7",
    "ON PK Fc 100 Hz Gain 3 dB BW Oct 1e300", "ON LS Fc 100 Hz Gain 3 dB Q 1e-200", "ON PK Fc 100 Hz Gain 3 dB Q 1e300",
    "ON PK Fc 100 Hz Gain 3 dB Q 5e-324", "ON PK Fc 100 Hz Gain 3 dB BW Oct 5e-324", "ON LS Fc 100 Hz Gain 6400 dB Q 0.7",
    "ON LS Fc 100 Hz Gain -12400 dB Q 0.7", "ON LS Fc 100 Hz Gain -13000 dB Q 0.7", "ON LS Fc 100 Hz Gain 12000 dB",
    "ON LSC Fc 23999 Hz Gain 5900 dB Q 0.7", "ON PK Fc 1000 Hz Gain 12000 dB Q 1", "ON PK Fc 24000 Hz Gain 3 dB Q 1",
    "ON PK Fc 23000 Hz Gain 3 dB BW Oct 1", "ON PK Fc 22050 Hz Gain 3 dB BW Oct 1", "ON PK Fc 30000 Hz Gain 3 dB Q 1",
    "ON LP Fc 30000 Hz", "ON HS Fc 23000 Hz Gain 6 dB", "ON PK Fc 1" + "0" * 310 + ".000 Hz Gain 1 dB Q 1",
    "ON PK Fc 17976931348623157" + "0" * 292 + ".000 Hz Gain 1 dB Q 1", "ON LP Fc 100 Hz Q 1e300",
    "ON BP Fc 1000 Hz Gain 6400 dB Q 1", "ON NO Fc 1000 Hz Q 1e-300", "ON AP Fc 1000 Hz BW Oct 1e300",
    "ON PK Fc 1e-300 Hz Gain 3 dB Q 1", "ON LS Fc 1e-300 Hz Gain 3 dB Q 0.7", "ON PK Fc 100 Hz Gain 3 dB Q 1 Fc 200 Hz",
    "ON PK Fc 100 Hz Q 1 Gain 3 dB", "ON PK Gain 3 dB Q 1 Fc 100 Hz", "ON LS 12 dB Fc 100 Hz Gain 3 dB BW Oct 1",
    "ON LSC 6 dB Fc 100 Hz Gain -3 dB", "ON HSC Fc 8000 Hz Gain 3 dB", "ON HSC Fc 8000 Hz Gain 3 dB Q 0.5",
    "ON MODAL Fc 63 Hz Gain -6 dB Q 3.5", "ON PEQ Fc 63 Hz Gain -6 dB BW Oct 0.3", "ON PK Fc 1_000 Hz Gain 3 dB Q 1",
    "ON PK Fc 100 Hz Gain 3_0 dB Q 1", "ON PK Fc 100 Hz Gain --3 dB Q 1", "ON PK Fc 100 Hz Gain 3e dB Q 1",
    "ON PK Fc 100 Hz Gain .5 dB Q .5", "ON PK Fc 100. Hz Gain 5. dB Q 1.", "ON PK Fc +100 Hz Gain +3 dB Q +1",
]


def fuzz_lines(n, seed=2026):
    """Lines of an EQ file made at random from the pieces EQ files are made of, odd ones among them."""
    rnd = random.Random(seed)
    nums = ["100", "1000", "63.5", "8.000", "50,0", "-3", "+2", "0", "0.0", "-0", "1e3", "1E-2", ".5", "5.", "1e308",
            "1e400", "-1e308", "nan", "inf", "1_000", "\u0661\u0660\u0660", "1.2.3", "--1", "e5", "20000", "20000.004",
            "19.99", "35", "35.001", "-36", "-36.5", "0.03", "27", "27.0001", "0.029", "12000", "6400", "-13000",
            "5e-324", "1e-200", "24000", "23999", "0.707", "0.9", "30", "2,5", "12", "6", "3.3", "-6.5", "0.70"]
    seps = [" ", " ", " ", "  ", "\t", "\u00a0", "\u3000", ""]
    types = ["ON PK", "OFF PK", "ON PEQ", "ON Modal", "ON LS", "ON LSC", "ON HS", "ON HSC", "ON LS 6dB", "ON HS 12dB",
             "ON LS12dB", "ON LSC 12 dB", "ON HS Q", "ON LP", "ON LPQ", "ON HP", "ON HPQ", "ON HP1", "ON LP1", "ON BP",
             "ON NO", "ON AP", "ON Notch", "ON All pass", "ON IIR", "ON None", "OFF HP", "OFF LS", "ON L-T", "on pk",
             "On Pk", "ON", "PK", "ON XYZ", "ON P\u212a", "ON L\u017f", "ON \u0131S", "OFF", "ONPK"]
    parts = ["Fc {n} Hz", "Fc{n}Hz", "Fc {n}\u00a0Hz", "Fc\u00a0{n} Hz", "Gain {n} dB", "Gain{n}dB", "Ga\u0131n {n} dB",
             "Q {n}", "Q{n}", "BW Oct {n}", "BW  Oct {n}", "{n} dB", "{n}dB", "T60 target {n} ms", "Fp {n} Qp {n}", "Hz",
             "dB", "{n}"]
    words = ["Filter", "Filter 1", "Filter  12", "filter", "FILTER 3", "Filter1", "Filter \u0661", "Filtre", "Filter 1 "]
    others = ["Channel: L", "Channel: all", "Channel: ALL", "Channel:", "Channel: L R", "Device: Speakers", "Device: all",
              "Include: x.txt", "Convolution: C:\\x.wav", "Convolution: x.wav", "Convolution: \\\\pc\\x.wav",
              "Copy: L=R", "Delay: 5 ms", "Stage: post-mix", "If: x", "ElseIf: y", "Else:", "EndIf:", "Eval: a=1",
              "VSTPlugin: x", "LoadPlugin: y", "Notes: hi", "Dated: Oct 1", "Room EQ V5", "Filter Settings file",
              "# Filter: ON PK Fc 100 Hz Gain 1 dB Q 1", "; Filter: ON PK Fc 100 Hz Gain 1 dB Q 1", "// comment",
              "GraphicEQ:", "Preamp:", "Preamp: 3", "[Gains]", "[Frequencies]"]
    plain_types = ["", "", "PK ", "LSQ ", "lsc ", "HS ", "PEQ ", "l\u017fq ", "XX ", "HSQ\t"]
    junk = "aZ09 .,;:-+_#[]=\u00a0\u0131\u017f\u0661\u3000\x0b\u2028\u00e9"

    def sep():
        return rnd.choice(seps)

    def number():
        return rnd.choice(nums)

    def filter_params():
        ps = [rnd.choice(types)]
        for _ in range(rnd.randint(0, 5)):
            ps.append(rnd.choice(parts).replace("{n}", number(), 1).replace("{n}", number()))
        if rnd.random() < 0.15:
            rnd.shuffle(ps)
        return "".join(p + sep() for p in ps)

    out = []
    for _ in range(n):
        r = rnd.random()
        if r < 0.55:
            line = f"{rnd.choice(words)}{sep()}:{sep()}{filter_params()}"
        elif r < 0.67:
            line = f"Preamp:{sep()}{number()}{sep()}{rnd.choice(['dB', 'db', 'DB', ' dB', '', ' Hz'])}"
        elif r < 0.75:
            points = "; ".join(f"{number()} {number()}" for _ in range(rnd.randint(0, 5)))
            line = f"GraphicEQ:{sep()}{points}"
        elif r < 0.85:
            joint = rnd.choice([" ", ", ", ";", "\t", " , "])
            line = rnd.choice(plain_types) + joint.join(number() for _ in range(rnd.randint(2, 4)))
        elif r < 0.95:
            line = rnd.choice(others)
        else:
            line = "".join(rnd.choice(junk) for _ in range(rnd.randint(1, 30)))
        out.append(sep() + line if rnd.random() < 0.1 else line)
    return out


def fuzz_texts(lines, n, seed=2027):
    """Whole texts of several of those lines, with any of the line breaks Python knows."""
    rnd = random.Random(seed)
    breaks = ["\n", "\n", "\r\n", "\r\n", "\r", "\u2028", "\x0b", "\x1c", "\x85"]
    return [rnd.choice(breaks).join(rnd.choice(lines) for _ in range(rnd.randint(2, 10))) for _ in range(n)]


REW = """Filter Settings file

Room EQ V5.31.3
Dated: Oct 26, 2026 10:02:11 AM

Notes:

Equaliser: Generic
Average 1
Filter  1: ON  PK       Fc   48.00 Hz  Gain  -7.50 dB  Q  4.200
Filter  2: ON  Modal    Fc   92.00 Hz  Gain  -3.00 dB  Q  6.100  T60 target   250 ms
Filter  3: ON  LS 12dB  Fc   150.0 Hz  Gain   3.00 dB
Filter  4: ON  HS Q     Fc   5000 Hz  Gain  -2.00 dB Q  0.800
Filter  5: ON  LP       Fc   18000 Hz
Filter  6: ON  HP1      Fc   25.00 Hz
Filter  7: ON  Notch    Fc   60.00 Hz
Filter  8: ON  All pass  Fc   1000 Hz  Q  0.707
Filter  9: ON  L-T      Fc   40.00 Hz  Q   0.90 Fp 25 Qp 0.60
Filter 10: ON  None
Filter 11: OFF PK       Fc  1000 Hz  Gain   2.00 dB  Q  1.000
Filter 12: OFF HP       Fc   30.00 Hz
"""

PEACE = """[Frequencies]
Frequency1=80
Frequency2=3000
Frequency3=9000
Frequency4=500
[Gains]
Gain1=5
Gain2=-2.5
Gain3=-3
Gain4=1
[Qualities]
Quality1=0.7
Quality2=2
Quality3=0.7
Quality4=1.2
[Filters]
Filter1=14
Filter3=15
Filter4=7
[Frequencies1]
Frequency4=1000
[General]
PreAmp=-6.2
[Gains2]
Gain1=3
"""

APO = """Preamp: -4 dB
Filter 1: ON PK Fc 200 Hz Gain 2 dB Q 1
Channel: L
Filter 2: ON PK Fc 300 Hz Gain 3 dB Q 1
Channel: all
GraphicEQ: 20 0; 1000 2; 20000 0
Include: other.txt
Filter 3: ON PK Fc 45000 Hz Gain 2 dB Q 1
Filter 4: OFF PK Fc 1000 Hz Gain -1 dB Q 2
Preamp: -0,5 dB
1000 -2 3
"""

HOSTILE = "\n".join(["Filter: ON LS Fc 100 Hz Gain 1e308 dB Q 0.7", "Filter: ON LS Fc 100 Hz Gain 1e-300 dB Q 0.7",
                     "Filter: ON PK Fc 100 Hz Gain 3 dB BW Oct 1e300", "Filter: ON LS Fc 100 Hz Gain 3 dB Q 1e-200",
                     "Preamp: 1e400 dB", "100 1e400 1", "Filter: ON PK Fc 1000 Hz Gain -2 dB Q 1"])

TEXTS = {
    "REW": REW, "Peace": PEACE, "APO": APO, "hostile": HOSTILE, "nothing": "just some words\nand more: here",
    "broken": "\x00\xff garbage", "empty": "", "widths": "Filter 1: ON PK Fc 3000 Hz Gain -2 dB BW Oct 1\n"
    "Filter 2: ON LSC 12 dB Fc 100 Hz Gain 4 dB Q 0.7\nFilter 3: OFF LP Fc 18000 Hz",
    "REW CRLF": REW.replace("\n", "\r\n"), "Peace CRLF": PEACE.replace("\n", "\r\n"),
    "REW words": "ROOM\n\n  eq\nFilter 1: ON PK Fc 100 Hz Gain 1 dB Q 1", "REW words 2": "f\u0131lter \u017fettings file",
    "Peace spaced": "  [ Gains ]\n[Gains] x\nGain1=1", "Peace dotless": "[Ga\u0131ns]\r\nGain1=1\r\n",
    "Peace odd": "[Frequencies]\nFrequency1=100\nFrequency2=1 000\nfrequency03=300\nFrequency4=400\nFrequency5=50000\n"
    "FREQUENCY6 = 600\nFrequency7=70,5\nFrequency=1\nFrequencyx=2\nFrequency\u0668=800\n[Gains]\nGain1=1\nGain2=2\n"
    "Gain3=3\nGain4=\nGain5=5\nGain6=-6\nGain7=40\n[Qualities]\nQuality1=1\nQuality2=1\nQuality3=0\nQuality4=1\n"
    "Quality5=1\nQuality6=0.5\nQuality7=1\n[Filters]\nFilter1=14\nFilter2=15\nFilter5=\nFilter6=14 \nFilter7=99\n"
    "[Gains1]\nGain1=0\n[Gains3]\nGain1=0,0\n[gains12]\nGain2=x\nGain3=-1\n[General]\nPreAmp=-3,25\n",
    "Peace no general": "[Frequencies]\nFrequency1=100\n[Qualities]\nQuality1=2\n",
    "Peace nothing": "[gains]\n",
    "scopes": "Preamp: -1 dB\nDevice: Speakers\nFilter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\nPreamp: -2 dB\nDevice: all\n"
    "Channel: L R\nGraphicEQ: 20 1\nChannel:\nFilter 2: ON PK Fc 200 Hz Gain 2 dB Q 2\nChannel: ALL\nPreamp: 0,5dB\n",
    "comments": "# Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n; Preamp: -3 dB\n// GraphicEQ: 20 1\n  #x\n"
    "Filter 2: ON PK Fc 100 Hz Gain 1 dB Q 1",
    "counted": "Filter: ON LP Fc 100 Hz\nFilter: ON LP Fc 200 Hz\nFilter: ON HP Fc 30 Hz\nCopy: L=R\nCopy: R=L\n"
    "Filter: ON PK Fc 100 Hz Gain 50 dB Q 1\nFilter: ON PK Fc 100 Hz Gain 50 dB Q 1\nFilter: ON XYZ Fc 1 Hz\n"
    "Filter: ON ABC Fc 1 Hz\nFilter: ON ABC Fc 1 Hz\nFilter: ON \u0130X Fc 1 Hz\nFilter: ON PK\nFilter: ON PK",
    "plain": "1000 -2 3\nLSQ 105 4 0.7\nhsc,8000,-3,0.7\nPK;1000;1;1\n100 2\n100 2 3 4\nx 1 2\n1e3 1 1\n"
    "\u0661\u0660\u0660 3 1\n20000.004 1 1\n100 40 1\n100 1 30\n100 1 0.029\n",
    "line breaks": "Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\rFilter 2: ON PK Fc 200 Hz Gain 1 dB Q 1\x0bPreamp: -1 dB"
    "\u2028Preamp: -2 dB\x1cFilter 3: ON PK Fc 300 Hz Gain 1 dB Q 1\x85Preamp: -1,5 dB\x1f",
    "preamps": "Preamp: 1e308 dB\nPreamp: 1e308 dB\nPreamp: -1e308 dB", "zero preamp": "Preamp: 0 dB\nPreamp: -0 dB",
    "rounding": "Filter: ON PK Fc 100.005 Hz Gain 2.675 dB Q 0.70715\nFilter: ON PK Fc 0.125e3 Hz Gain 1.005 dB Q 1.00005\n"
    "Preamp: -2.675 dB",
}

SUMMARY_TEXTS = [
    "Preamp: -3,3 dB\nGraphicEQ: 20 -1; 1000 0; 20000 2\n", "Device: Speakers\nPreamp: 1 dB", "Include: other.txt\n",
    "Convolution: room.wav\n", "hello\n", "", "Convolution: C:\\IRs\\room.wav\n", "Convolution: \\\\pc\\IRs\\room.wav",
    "Convolution: C:/IRs/room.wav", "Convolution:C:\\x.wav", "Convolution: 1:\\x.wav", "Filter: ONx PK", "Filter: ON",
    "Filter: on PK", "Filter: ON\u0345 PK", "Filter: ON\u00b2 PK", "Filter: ON_ PK", "Filter: ON-PK", "Filter: ON\u0661",
    "Filter: OFF PK", "Filter:  ON", "Preamp: \u0661 dB", "Preamp: 1,5dB", "Preamp: 1.5.5 dB", "Preamp: +1 dB",
    "Preamp: - 1 dB", "Preamp: 1e3 dB", "Preamp: x", "Preamp: 1" + "0" * 400 + " dB",
    "Preamp: 1" + "0" * 400 + " dB\nPreamp: -1" + "0" * 400 + " dB", "LoadPlugin: x", "Copy: L=R", "Stage: pre-mix",
    "Delay: 10 ms", "Channel: L", "Preamp: 1 dB\n\nDevice: x", "# x\nInclude: y", "# Device: x\nPreamp: 1 dB",
    "GraphicEQ:", "Hello: world", "  \n\t\n", "Preamp: -1 dB\r\nFilter 1: ON PK Fc 1 Hz Gain 1 dB Q 1\r\n",
    "a\x1cDevice: x", "a\x1fDevice: x", "Filter 1: ON PK\u2028Include: x", "If: a\nEval: b\nVSTPlugin: c",
]

NAMES = [
    "Truthear GATe to Harman - Best fit - filters.txt", "Samson SR950 ParametricEQ.txt", "Moondrop Aria EqualizerAPO.txt",
    "EQ.txt", "x - website autoeq whatever.txt", "A \u2013 filters.txt", "A_GraphicEQ.txt", "A FixedBandEQ EQ filters.txt",
    "  .txt", ".hidden", "..txt", "a.b.c.txt", "C:\\Users\\me\\Saved EQs\\Mine - Best fit.txt", "D:foo EQ.txt",
    "folder/sub/Name EQ.TXT", "\u017fomething filter\u017f.txt", "F\u0131lters.txt", "x" * 200 + ".txt",
    "EQ EQ EQ.txt", "-\u2013_ EQ.txt", "Name\n.txt", "Name - Best Fit - filters (2).txt", "noext", "Name - Best fit",
    "Name-filter.txt", "Name - filterss.txt", "Name - Website AutoEQ (oratory1990).txt", "Name -  best   fit.txt",
    "Name\tEQ.txt", "Name\u3000EQ.txt", "ParametricEQ.txt", "\\\\server\\share", "\\\\server\\share\\x EQ.txt",
    "C:\\", "C:", "", "Name.\u00e9t\u00e9", "\u00e9\u00e9 - Best fit.txt", "A" * 79 + "\u00e9" * 5 + ".txt",
    "Name graphiceq GRAPHICEQ.txt", "Name - Best fitEQ.txt", "NameEQ.txt", "Name eqeq.txt",
]

LEVEL_TEXTS = [
    "GraphicEQ: 20 0; 1000 0; 2000 6; 20000 6", "Preamp: 0 dB", "Preamp: -2 dB\nConvolution: C:\\x.wav",
    "Channel: L\nFilter 1: ON PK Fc 1000 Hz Gain 10 dB Q 1\nChannel: all\nPreamp: -1 dB",
    "Filter 1: ON LP Fc 2000 Hz\nFilter 2: ON IIR Order 2 Coefficients 1 0 0 1 0 0",
    "Filter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\nFilter 2: ON PK Fc 3000 Hz Gain -4 dB Q 2",
    "Preamp: -6.4 dB\nFilter 1: ON LSC Fc 105 Hz Gain 6.4 dB Q 0.7\nFilter 2: ON HSC Fc 10000 Hz Gain -2.1 dB Q 0.7",
    "Preamp: -3 dB\nFilter 1: ON PK Fc 2000 Hz Gain 5 dB Q 1\nFilter 2: OFF PK Fc 500 Hz Gain 9 dB Q 1",
    "Preamp: -5000 dB", "Preamp: 4000 dB", "GraphicEQ: 20 -5000; 20000 -5000", "GraphicEQ: 20 5000",
    "Preamp: 9999999999999999999999999999 dB", "Preamp: nan dB", "Preamp: -3 dB",
    "Filter 1: ON PK Fc 1000 Hz Gain 1e308 dB Q 1", "Filter 1: ON LS Fc 100 Hz Gain 20000 dB Q 0.7",
    "Filter 1: ON LS Fc 100 Hz Gain 6400 dB Q 0.7", "Filter 1: ON PK Fc 1000 Hz Gain 12000 dB Q 1",
    "Filter 1: ON PK Fc 1000 Hz Gain -12400 dB Q 1", "Filter 1: ON LP Fc 1000 Hz Q 1e300",
    "Filter 1: ON BP Fc 1000 Hz Gain 6400 dB Q 1", "Filter 1: ON LSC Fc 23999 Hz Gain 5900 dB Q 0.7",
    "Filter 1: ON LSC Fc 23999 Hz Gain 5800 dB Q 0.7", "GraphicEQ: 1000 3; 20 -3; 20000 0; 500 1",
    "GraphicEQ: 1000 3; 1000 1; 1000 2", "GraphicEQ: 1000 3", "GraphicEQ: 0 3; -5 1; x 2; 100; 100 2 3; 200 y; 300 4",
    "GraphicEQ: 20,5 1,5; 100 2", "GraphicEQ: 20 1\nGraphicEQ: 20 1", "GraphicEQ:", "GraphicEQ: 1e-320 1; 1e308 2",
    "Filter 1: ON LP Fc 1000 Hz\nFilter 2: ON HP Fc 100 Hz Q 2\nFilter 3: ON BP Fc 1000 Hz\nFilter 4: ON NO Fc 60 Hz\n"
    "Filter 5: ON AP Fc 1000 Hz Q 0.7\nFilter 6: ON LS 12dB Fc 100 Hz Gain 6 dB\nFilter 7: ON HS Fc 8000 Hz Gain -3 dB",
    "Filter 1: ON PK Fc 30000 Hz Gain 3 dB Q 1", "Filter 1: ON PK Fc 100 Hz Gain 3 dB", "Filter 1: OFF XYZ Fc 1 Hz",
    "Filter 1: ON None", "Copy: L=R", "Include: x", "Delay: 1 ms", "Stage: post-mix", "If: x", "ElseIf: x", "Else:",
    "EndIf:", "Eval: x", "VSTPlugin: x", "LoadPlugin: x", "Device: Speakers\nPreamp: -6 dB\nDevice: all\nPreamp: -1 dB",
    "Device: Speakers\nConvolution: C:\\x.wav", "# Preamp: -6 dB\n; Preamp: -1 dB", "Preamp: -1,5 dB\nPreamp: -2.25dB",
    "1000 -2 3", "",
]

LISTEN = [
    [], [{"type": "PK", "freq": 100, "gain": 6, "q": 0.7}, {"type": "PK", "freq": 3000, "gain": -4, "q": 2}],
    [{"type": "LSQ", "freq": 105, "gain": 6.4, "q": 0.7}, {"type": "HSQ", "freq": 10000, "gain": -2.1, "q": 0.7}],
    [{"type": "PK", "freq": 2000, "gain": 5, "q": 1}, {"type": "PK", "freq": 500, "gain": 9, "q": 1, "enabled": False}],
    [{"type": "PK", "freq": 1000, "gain": -12, "q": 1}], [{"type": "PK", "freq": 1000, "gain": 6, "q": 1, "enabled": False}],
    [{"type": "PK", "freq": 20, "gain": 35, "q": 0.03}, {"type": "HSQ", "freq": 20000, "gain": -36, "q": 27}],
    [{"type": "PK", "freq": 23000, "gain": 3, "q": 1}, {"type": "LSQ", "freq": 20, "gain": 0, "q": 1}],
    [{"type": "PK", "freq": f, "gain": g, "q": q} for f, g, q in ((31, 2, 0.8), (62, -1.5, 1.2), (125, 3, 2), (250, -2, 1),
                                                                     (500, 1, 0.7), (1000, -3, 4), (2000, 2.5, 1.5),
                                                                     (4000, -4, 3), (8000, 3.5, 2), (16000, -2, 0.9))],
]

FLOATS = ["100", " 100 ", "1_000", "_1", "1_", "1__0", "1_.5", "1._5", "1e1_0", "1_e5", "1e5", "1E5", "1e", "e5", ".5",
          "5.", ".", "+.5", "-.5e-3", "inf", "-inf", "Infinity", "+nan", "nan", "NaN", "infinit", "1e400", "-1e400",
          "1e-400", "0x10", "1,5", "\uff11\uff10\uff10", "\u0661\u0660\u0660", "\u00a0100\u00a0", "\u3000100", "1\x1c",
          "1\x00", "", " ", "1 0", "--1", "+-1", "1.2.3", "0e0", "-0", "00001", "1" * 400, "9" * 310,
          "0." + "0" * 400 + "1", "1e-324", "2.4703282292062328e-324", "4.9e-324", "1.7976931348623157e308",
          "1.7976931348623159e308", "\u0663.\u0665", "3\u0663", "1\u2028", "1\x85", "\x1c1", "1\x7f", "\u0661_\u0660",
          "\u00b2", "1\u00e9", "\t1e5\r\n", "+1E+5", "-.0", "1.e5"]


def ranges(pattern):
    """Every character a pattern matches, as [first, last] runs."""
    out, start = [], None
    for c in range(0x110000):
        if pattern.fullmatch(chr(c)):
            if start is None:
                start = c
        elif start is not None:
            out.append([start, c - 1])
            start = None
    if start is not None:
        out.append([start, 0x10FFFF])
    return out


def record_python(rnd):
    """Python's own rules that reading EQ text depends on."""
    letters = re.compile("[a-z]", re.I)
    extra = [c for c in range(128, 0x110000) if letters.fullmatch(chr(c))]
    classes = {"space": ranges(re.compile(r"\s")), "digit": ranges(re.compile(r"\d")),
               "word": ranges(re.compile(r"\w")),
               "letters": {x: [c for c in extra if re.fullmatch(x, chr(c), re.I)] for x in string.ascii_lowercase}}
    values = [0.125, 0.375, 2.675, 1.005, -0.001, -0.0, 0.0, 1e308, 5e-324, 123.456789, 0.70710678, 20000.004, 1e16 + 2,
              2.5, 0.5, 1.5, -2.5, 45000.0, 123456.7, 1234567.0, 0.0001, 0.00001, 999999.5, 9999995.0, 1e16, 0.03, 27.0,
              -36.0, 1234565.0, 100.005, 1e-5, 0.1, 3.0]
    values += [rnd.uniform(-1, 1) * 10 ** rnd.uniform(-8, 8) for _ in range(120)]
    rounds = [[exact(x), n, exact(round(x, n))] for x in values for n in (0, 1, 2, 3, 4)]
    formats = [[exact(x), format(x, "g")] for x in values + [float("inf"), float("-inf"), float("nan")]]
    breaks = ["a\nb", "a\r\nb", "a\rb", "a\x0bb\x0cc", "a\x1cb\x1dc\x1ed\x1fe", "a\x85b", "a\u2028b\u2029c", "a\n",
              "a\n\n", "\n", "", "a\r\n\r\nb", "a\n\rb", "\r", "a\u2028"]
    squares = []
    for _ in range(200000):
        x = rnd.uniform(-1e3, 1e3) * 10 ** rnd.uniform(-150, 150)
        if x ** 2 != x * x:
            squares.append([exact(x), exact(x ** 2)])
            if len(squares) >= 40:
                break
    squares += [[exact(x), attempt(lambda x=x: exact(x ** 2))] for x in (3.0, -2.5, 1e154, 1.4e154, 1e-160, 1e-170, 0.0)]
    pow10 = [[exact(y), attempt(lambda y=y: exact(10 ** y))] for y in
             (-310.0, -320.0, -330.0, 300.5, 308.25, 308.26, 400.0, -0.5, 0.0, 1e-20, 0.025, -0.15, 160.0, 147.5, 82.5)]
    sums = [[1e100, 1.0, -1e100], [0.1] * 10, [1e308, 1e308, -1e308], [1.0, 1e-16, 1e-16, -1.0], [-0.0, -0.0],
            [5e-324, -5e-324, 1.0], [1e16, 1.0, -1e16, 3.5], [float("inf"), 1.0], [3.0]]
    sums += [[rnd.uniform(-1, 1) * 10 ** rnd.uniform(-30, 30) for _ in range(241)] for _ in range(2)]
    return {"classes": classes, "float": [[s, attempt(lambda s=s: exact(float(s)))] for s in FLOATS],
            "round": rounds, "g": formats, "splitlines": [[t, t.splitlines()] for t in breaks],
            "squares": squares, "pow10": pow10, "sum": [[[exact(v) for v in vs], exact(sum(vs))] for vs in sums]}


def record_apo(apoline, eqtext, line):
    """One Filter line (the text after "Filter N:"): APO's reading of it and its filter, and the app's."""
    parsed = attempt(lambda: apoline.parse(line))
    out = {"line": line, "parse": enc(parsed),
           "filter_line": [enc(attempt(lambda fs=fs: eqtext.filter_line(line, fs))) for fs in (eqtext.FS, FS_ALSO)]}
    if isinstance(parsed, tuple) and parsed[0] == "biquad":
        b = parsed[1]
        out["centre"] = attempt(lambda: exact(apoline.centre(b)))
        out["shelf_s"] = attempt(lambda: exact(apoline.shelf_s(b))) if b["kind"] in ("LS", "HS") else None
        for fs in (48000, FS_ALSO):
            c = attempt(lambda fs=fs: apoline.coefficients(b, fs))
            out[f"coefficients {fs}"] = enc(c)
            if isinstance(c, tuple):
                out[f"gain_db {fs}"] = [attempt(lambda f=f, fs=fs, c=c: exact(apoline.gain_db(c, f, fs))) for f in GAIN_AT]
    return out


def apo_db(kind, freq, gain, value, by_width, corner, f, fs):
    """tests\\eq\\test_eqtext.py's transcription of Equalizer APO's maths: the filter's dB at f."""
    import numpy as np
    a = 10 ** (gain / 40)
    at = freq
    if corner:
        s = value if by_width else 1 / ((1 / (value * value) - 2) / (a + 1 / a) + 1)
        c = 10 ** (abs(gain) / 80 / s)
        at = freq * c if kind == "LS" else freq / c
    w = 2 * math.pi * at / fs
    sn, cs = math.sin(w), math.cos(w)
    if not by_width:
        alpha = sn / (2 * value)
    elif kind in ("LS", "HS"):
        alpha = sn / 2 * math.sqrt((a + 1 / a) * (1 / value - 1) + 2)
    else:
        alpha = sn * math.sinh(math.log(2) / 2 * value * w / sn)
    beta = 2 * math.sqrt(a) * alpha
    if kind == "PK":
        b0, b1, b2, a0, a1, a2 = 1 + alpha * a, -2 * cs, 1 - alpha * a, 1 + alpha / a, -2 * cs, 1 - alpha / a
    elif kind == "LS":
        b0, b1, b2 = a * ((a + 1) - (a - 1) * cs + beta), 2 * a * ((a - 1) - (a + 1) * cs), a * ((a + 1) - (a - 1) * cs - beta)
        a0, a1, a2 = (a + 1) + (a - 1) * cs + beta, -2 * ((a - 1) + (a + 1) * cs), (a + 1) + (a - 1) * cs - beta
    else:
        b0, b1, b2 = a * ((a + 1) + (a - 1) * cs + beta), -2 * a * ((a - 1) + (a + 1) * cs), a * ((a + 1) + (a - 1) * cs - beta)
        a0, a1, a2 = (a + 1) - (a - 1) * cs + beta, 2 * ((a - 1) - (a + 1) * cs), (a + 1) - (a - 1) * cs - beta
    b0, b1, b2, a1, a2, a0 = b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0, 1.0
    phi = np.sin(2 * np.pi * f / fs / 2) ** 2
    return (10 * np.log10((b0 + b1 + b2) ** 2 - 4 * (b0 * b1 + 4 * b0 * b2 + b1 * b2) * phi + 16 * b0 * b2 * phi * phi)
            - 10 * np.log10((a0 + a1 + a2) ** 2 - 4 * (a0 * a1 + 4 * a0 * a2 + a1 * a2) * phi + 16 * a0 * a2 * phi * phi))


# (how APO reads each of the test's forms: its type, frequency, gain, Q or S or width, whether that's a slope or
# width, and whether the frequency is a shelf's corner, as tests\eq\test_eqtext.py's CASES give them)
APO_READS = [("PK", 1000, 4, 1.4, False, False), ("PK", 250, -3, 0.8, False, False), ("PK", 63, -6, 3.5, False, False),
             ("PK", 3000, -2, 1, True, False), ("PK", 12000, 5, 0.5, True, False), ("LS", 100, 5, 0.9, True, False),
             ("HS", 8000, -3, 0.9, True, False), ("LS", 120, 6, 0.707, False, True), ("HS", 6000, 4, 0.9, False, True),
             ("LS", 105, 6.4, 0.7, False, False), ("HS", 10000, -2.1, 1.0, True, False), ("LS", 100, 4, 1.0, True, False),
             ("LS", 200, 4, 0.5, True, True), ("HS", 4000, -5, 1.0, True, True), ("LS", 80, 3, 1.0, True, True),
             ("PK", 50, -10, 2.5, False, False), ("PK", 8000, 2, 2, False, False)]


def record_forms(eqtext, engines):
    """Each form of a Filter line: the app's filter for it and the dB the app draws for it on the test's grid,
    beside the test's transcription of what Equalizer APO plays."""
    import numpy as np
    f = np.geomspace(20, 20000, 240)
    cases = []
    for line, apo in zip(FORMS, APO_READS):
        kind, flt = eqtext.filter_line(line, eqtext.FS)
        db = engines.filter_db(flt["type"], f, flt["freq"], flt["gain"], flt["q"], eqtext.FS)
        cases.append({"line": line, "apo": [apo[0], *[exact(float(v)) for v in apo[1:4]], apo[4], apo[5]],
                      "filter": enc(flt), "db": [num(float(v), 9) for v in db],
                      "apo_db": [num(float(v), 9) for v in apo_db(*apo, f, eqtext.FS)]})
    return {"f": [exact(float(v)) for v in f], "cases": cases}


def record(app):
    import apoline
    from eq import engines, eqtext, settings
    from switcher import eqfile, level
    from ui import audio
    from_copy(app, apoline, engines, eqtext, settings, eqfile, level, audio)
    import textfile
    with open(os.path.join(app.source, "tests", "helpers", "apo.py"), encoding="utf-8") as fh:
        helpers = {}
        exec(compile(fh.read(), "apo.py", "exec"), helpers)  # (the tests' stand-in EQ files, byte for byte)
    stand_ins = {"EarPods.txt": textfile.decode(helpers["EARPODS"]), "Samson.txt": textfile.decode(helpers["SAMSON"])}
    rnd = random.Random(2026)
    fuzz = fuzz_lines(FUZZ_LINES)
    texts = dict(TEXTS, **{f"stand-in {k}": v for k, v in stand_ins.items()})
    texts.update({f"fuzz {i}": t for i, t in enumerate(fuzz_texts(fuzz, FUZZ_TEXTS))})

    def read(text, fs):
        return enc(attempt(lambda: eqtext.read(text, fs)))

    def summary(text):
        try:
            return enc(eqfile.summary(text))
        except eqfile.NotAnEqFile as e:
            return {"refused": str(e)}
        except Exception as e:  # noqa: BLE001
            return {"raises": type(e).__name__}

    def filter_rest(line):
        m = apoline.COMMAND.match(line.strip())
        return m[2] if m and m[1].lower() == "filter" else None

    fuzz_filters = [r for r in map(filter_rest, fuzz) if r is not None]
    return {
        "python": record_python(rnd),
        "limits": {k: settings.UI_LIMITS["edit." + k] for k in ("freq", "gain", "q")},
        "fs": eqtext.FS,
        "lines": [record_apo(apoline, eqtext, line) for line in LINES + fuzz_filters],
        "forms": record_forms(eqtext, engines),
        "plain": [[s, enc(attempt(lambda s=s: eqtext.plain_line(s)))] for s in
                  [t.strip() for t in TEXTS["plain"].splitlines()] + [line.strip() for line in fuzz]],
        "texts": [{"name": k, "text": t, "read": read(t, eqtext.FS), "read 44100": read(t, FS_ALSO),
                   "summary": summary(t), "level": enc(attempt(lambda t=t: level.level(t))),
                   "level 44100": enc(attempt(lambda t=t: level.level(t, FS_ALSO)))} for k, t in texts.items()],
        "lines read": [[line, read(line, eqtext.FS), summary(line), enc(attempt(lambda line=line: level.level(line)))]
                       for line in fuzz],
        "summaries": [[t, summary(t)] for t in SUMMARY_TEXTS],
        "names": [[n, eqfile.name_from_file(n)] for n in NAMES],
        "levels": [[t, enc(attempt(lambda t=t: level.level(t))), enc(attempt(lambda t=t: level.level(t, FS_ALSO)))]
                   for t in LEVEL_TEXTS],
        "grid": [exact(v) for v in level.GRID], "aw": [exact(v) for v in level.AW],
        "listen": [[enc(fl), sr, enc(attempt(lambda fl=fl, sr=sr: audio.levels(fl, sr)))]
                   for fl in LISTEN for sr in (48000, FS_ALSO)],
    }


def main():
    with app_copy() as app:
        write_fixture(OUT, record(app))


if __name__ == "__main__":
    main()
