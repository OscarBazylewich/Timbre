"""Listen's test files ("Your audio file…"), written by the Python app's soundfile, and what 1.7.17's read_file makes
of each: the fixtures the Rust audio crate's file reading is checked against (rust\\audio\\tests\\fixtures\\files\\
and rust\\audio\\tests\\fixtures\\read_file.json; spike S3 made them, spikes\\S3-audio\\DECISION.md).

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\record_audio_files_fixtures.py             makes files\\ and records read_file.json, all of them
    PY rust\\tools\\record_audio_files_fixtures.py --only NAME  makes and records only these cases (one or more
                                                               names of CASES), the others' files and record kept as
                                                               they are (a full run changes every Ogg, float and
                                                               double file: see below)
    PY rust\\tools\\record_audio_files_fixtures.py --raw DIR    the same as the first, and keeps each of read_file's
                                                               results in DIR as raw float32 (<case>@<rate>.f32,
                                                               never committed), for sample-by-sample numbers
    PY rust\\tools\\record_audio_files_fixtures.py --long DIR   five-minute files made in DIR, and read_file's time
                                                               for each (DIR\\python-times.json, never committed)

Everything runs in a copy of python-final (rust\\tools\\fixtures_common.py). The sound in every file is the app's own
music loop (ui\\audio.music_loop at the file's rate; mono files: left and right averaged), so the files are the same
at every run except the Ogg files, whose stream serial number libsndfile draws at random, and the float and double
ones, whose PEAK chunk holds the time they were written. Each file is written by
soundfile (libsndfile 1.2.2: libmpg123 and LAME for MP3, libvorbis, libopus, libFLAC), then read by the app's own
ui\\audio.read_file at the two usual sound card rates, 48 and 44.1 kHz, as Listen reads "Your audio file…": whole,
the first 2 channels (mono in both ears), resampled by SciPy's resample_poly; and at the file's own rate when that is
neither (soundfile's own samples, nothing resampled). Nothing asks for a sound device: the sound library (sounddevice)
is never loaded, and the record is refused if it was.

What is recorded of each result (read_file.json): the frames, the level of each ear (dB), the RMS of each
50 ms block, the RMS in each third-octave band (a band-pass biquad of Q 4.32 run as SciPy's lfilter runs it, as
rust\\audio's checks measure Listen's sounds), the CRC-32 of the float32 samples and the first frames. A file
1.7.17 can't read is recorded with the words it raised. For the files of 3 to 8 channels, the levels and bands of
each channel as soundfile reads them are recorded too, so a check can tell which channels a reader took.
"""
import json
import os
import shutil
import struct
import sys
import time
import zlib

import numpy as np

from fixtures_common import ROOT

FIXTURES = os.path.join(ROOT, "rust", "audio", "tests", "fixtures")
FILES = os.path.join(FIXTURES, "files")
RECORD = os.path.join(FIXTURES, "read_file.json")
LIMIT = 2_000_000  # (bytes: the files committed, all together)
CARD_RATES = (48000, 44100)
# (third-octave bands from 25 Hz to 20 kHz: rust\\audio's 25 Hz to 16 kHz, and 20 kHz for the top of a resampler)
BANDS = [1000 * 2 ** (k / 3) for k in range(-16, 14)]
BAND_Q = 2 ** (1 / 6) / (2 ** (1 / 3) - 1)
BLOCK = 0.05  # (seconds a block)
HEAD = 4  # (frames kept as they are)

# name: (soundfile format, subtype, rate, channels, seconds, what else)
#   "vorbis order": more than 2 channels in Ogg's order (front left, centre, front right, …): the music's left in
#   channel 0, its right in channel 2, other sounds in the rest; "wav order": left in 0, right in 1, others after;
#   "cbr", "vbr": LAME's constant or variable bitrate; "cut": the file's bytes cut at 55 %; "id3": an ID3v2.3 tag with
#   a 24 KB picture before the sound, an ID3v1 tag after it; "opus head": Opus's output gain set to +3 dB and its
#   input rate to 44.1 kHz (the page's CRC made again); "text": a text file, not a sound; "big": written big-endian
#   (a WAV file is then RIFX); "little": written little-endian (a 24-bit AIFF-C file is then '42n1', a 32-bit one
#   '23ni'); "sowt": little-endian with the AIFF-C compression renamed 'sowt', the tag libsndfile writes for 16 bits
#   and reads at any width; "in wav": the MP3 in a WAV file of format 0x55 (MPEGLAYER3WAVEFORMAT), which libsndfile
#   can't write; "zeros": 100 zero bytes before the MP3
#   The files of 8 kHz and 22.05 kHz from "wavex-alaw" on are the kinds DECISION.md's "Kinds that can't be kept" names
#   (those mended here and those refused) and the MP3 behind zero bytes of its damaged files; the Opus file of 9
#   channels is the last of those kinds (more than 8 channels: libsndfile writes channel mapping family 255).
CASES = {
    "wav-pcm16-44100-2.wav": ("WAV", "PCM_16", 44100, 2, 1.0, None),
    "wav-pcm24-48000-1.wav": ("WAV", "PCM_24", 48000, 1, 0.75, None),
    "wav-pcm32-44100-2.wav": ("WAV", "PCM_32", 44100, 2, 0.25, None),
    "wav-float-48000-2.wav": ("WAV", "FLOAT", 48000, 2, 0.25, None),
    "wav-double-22050-1.wav": ("WAV", "DOUBLE", 22050, 1, 0.25, None),
    "wav-u8-11025-1.wav": ("WAV", "PCM_U8", 11025, 1, 1.0, None),
    "wav-ulaw-8000-1.wav": ("WAV", "ULAW", 8000, 1, 1.0, None),
    "wav-alaw-8000-1.wav": ("WAV", "ALAW", 8000, 1, 1.0, None),
    "wav-imaadpcm-22050-2.wav": ("WAV", "IMA_ADPCM", 22050, 2, 1.0, None),
    "wav-msadpcm-22050-1.wav": ("WAV", "MS_ADPCM", 22050, 1, 1.0, None),
    "wav-gsm610-8000-1.wav": ("WAV", "GSM610", 8000, 1, 1.0, None),
    "wavex-pcm16-16000-4.wav": ("WAVEX", "PCM_16", 16000, 4, 0.5, "wav order"),
    "wav-pcm16-44101-2.wav": ("WAV", "PCM_16", 44101, 2, 0.25, None),
    "flac-16-44100-2.flac": ("FLAC", "PCM_16", 44100, 2, 1.5, None),
    "flac-24-96000-2.flac": ("FLAC", "PCM_24", 96000, 2, 0.25, None),
    "flac-16-48000-6.flac": ("FLAC", "PCM_16", 48000, 6, 0.3, "wav order"),
    "flac-8-8000-1.flac": ("FLAC", "PCM_S8", 8000, 1, 1.0, None),
    "ogg-vorbis-44100-2.ogg": ("OGG", "VORBIS", 44100, 2, 3.0, None),
    "ogg-vorbis-22050-1.ogg": ("OGG", "VORBIS", 22050, 1, 2.0, None),
    "ogg-vorbis-48000-6.ogg": ("OGG", "VORBIS", 48000, 6, 1.0, "vorbis order"),
    "opus-48000-2.opus": ("OGG", "OPUS", 48000, 2, 3.0, None),
    "opus-16000-1.opus": ("OGG", "OPUS", 16000, 1, 2.0, None),
    "opus-48000-6.opus": ("OGG", "OPUS", 48000, 6, 1.0, "vorbis order"),
    "opus-48000-2-head.opus": ("OGG", "OPUS", 48000, 2, 1.0, "opus head"),
    "ogg-opus-48000-2.ogg": ("OGG", "OPUS", 48000, 2, 1.0, None),
    "mp3-cbr-44100-2.mp3": ("MP3", "MPEG_LAYER_III", 44100, 2, 3.0, "cbr"),
    "mp3-vbr-48000-2.mp3": ("MP3", "MPEG_LAYER_III", 48000, 2, 2.0, "vbr"),
    "mp3-22050-1.mp3": ("MP3", "MPEG_LAYER_III", 22050, 1, 2.0, None),
    "mp3-8000-1.mp3": ("MP3", "MPEG_LAYER_III", 8000, 1, 1.0, None),
    "mp3-id3-44100-2.mp3": ("MP3", "MPEG_LAYER_III", 44100, 2, 1.0, "id3"),
    "aiff-pcm16-44100-2.aiff": ("AIFF", "PCM_16", 44100, 2, 0.25, None),
    "aiff-pcm24-48000-1.aif": ("AIFF", "PCM_24", 48000, 1, 0.5, None),
    "aiff-float-22050-2.aiff": ("AIFF", "FLOAT", 22050, 2, 0.25, None),
    "aiff-s8-8000-1.aiff": ("AIFF", "PCM_S8", 8000, 1, 1.0, None),
    "au-pcm16-8000-1.au": ("AU", "PCM_16", 8000, 1, 0.25, None),
    "caf-pcm16-8000-1.caf": ("CAF", "PCM_16", 8000, 1, 0.25, None),
    "w64-pcm16-8000-1.w64": ("W64", "PCM_16", 8000, 1, 0.25, None),
    "rf64-pcm16-8000-1.rf64": ("RF64", "PCM_16", 8000, 1, 0.25, None),
    "empty-44100-2.wav": ("WAV", "PCM_16", 44100, 2, 0.0, None),
    "cut-wav-22050-1.wav": ("WAV", "PCM_16", 22050, 1, 0.5, "cut"),
    "cut-flac-22050-1.flac": ("FLAC", "PCM_16", 22050, 1, 0.5, "cut"),
    "cut-mp3-44100-2.mp3": ("MP3", "MPEG_LAYER_III", 44100, 2, 1.0, "cut"),
    "cut-ogg-44100-2.ogg": ("OGG", "VORBIS", 44100, 2, 1.0, "cut"),
    "cut-opus-48000-2.opus": ("OGG", "OPUS", 48000, 2, 1.0, "cut"),
    "text.mp3": (None, None, 0, 0, 0.0, "text"),
    "wavex-alaw-8000-1.wav": ("WAVEX", "ALAW", 8000, 1, 0.25, None),
    "wavex-ulaw-8000-1.wav": ("WAVEX", "ULAW", 8000, 1, 0.25, None),
    "rf64-alaw-8000-1.wav": ("RF64", "ALAW", 8000, 1, 0.25, None),
    "rf64-ulaw-8000-1.wav": ("RF64", "ULAW", 8000, 1, 0.25, None),
    "caf-alaw-8000-1.caf": ("CAF", "ALAW", 8000, 1, 0.25, None),
    "caf-ulaw-8000-1.caf": ("CAF", "ULAW", 8000, 1, 0.25, None),
    "rifx-pcm16-8000-2.wav": ("WAV", "PCM_16", 8000, 2, 0.25, "big"),
    "rifx-pcm24-8000-1.wav": ("WAV", "PCM_24", 8000, 1, 0.25, "big"),
    "rifx-pcm32-8000-1.wav": ("WAV", "PCM_32", 8000, 1, 0.25, "big"),
    "rifx-u8-8000-1.wav": ("WAV", "PCM_U8", 8000, 1, 0.25, "big"),
    "rifx-float-8000-1.wav": ("WAV", "FLOAT", 8000, 1, 0.25, "big"),
    "rifx-double-8000-1.wav": ("WAV", "DOUBLE", 8000, 1, 0.25, "big"),
    "rifx-alaw-8000-1.wav": ("WAV", "ALAW", 8000, 1, 0.25, "big"),
    "rifx-ulaw-8000-1.wav": ("WAV", "ULAW", 8000, 1, 0.25, "big"),
    "rifx-imaadpcm-8000-1.wav": ("WAV", "IMA_ADPCM", 8000, 1, 0.25, "big"),
    "rifx-msadpcm-8000-1.wav": ("WAV", "MS_ADPCM", 8000, 1, 0.25, "big"),
    "aifc-42n1-8000-1.aiff": ("AIFF", "PCM_24", 8000, 1, 0.25, "little"),
    "aifc-sowt24-8000-1.aiff": ("AIFF", "PCM_24", 8000, 1, 0.25, "sowt"),
    "aifc-sowt32-8000-1.aiff": ("AIFF", "PCM_32", 8000, 1, 0.25, "sowt"),
    "wav-mp3-22050-1.wav": ("MP3", "MPEG_LAYER_III", 22050, 1, 0.5, "in wav"),
    "zeros-mp3-22050-1.mp3": ("MP3", "MPEG_LAYER_III", 22050, 1, 0.5, "zeros"),
    "zeros-mp3-22050-1.wav": ("MP3", "MPEG_LAYER_III", 22050, 1, 0.5, "zeros"),
    "wav-g721-8000-1.wav": ("WAV", "G721_32", 8000, 1, 0.25, None),
    "wav-nms16-8000-1.wav": ("WAV", "NMS_ADPCM_16", 8000, 1, 0.25, None),
    "wav-nms24-8000-1.wav": ("WAV", "NMS_ADPCM_24", 8000, 1, 0.25, None),
    "wav-nms32-8000-1.wav": ("WAV", "NMS_ADPCM_32", 8000, 1, 0.25, None),
    "aifc-gsm610-8000-1.aiff": ("AIFF", "GSM610", 8000, 1, 0.25, None),
    "aifc-ima4-8000-1.aiff": ("AIFF", "IMA_ADPCM", 8000, 1, 0.25, None),
    "caf-alac16-8000-1.caf": ("CAF", "ALAC_16", 8000, 1, 0.25, None),
    "caf-s8-8000-1.caf": ("CAF", "PCM_S8", 8000, 1, 0.25, None),
    "wav-pcm16-8000-27.wav": ("WAV", "PCM_16", 8000, 27, 0.02, "wav order"),
    "wavex-pcm16-8000-19.wav": ("WAVEX", "PCM_16", 8000, 19, 0.02, "wav order"),
    "caf-pcm16-8000-27.caf": ("CAF", "PCM_16", 8000, 27, 0.02, "wav order"),
    "opus-48000-9.opus": ("OGG", "OPUS", 48000, 9, 0.25, "wav order"),
}


# ---------------------------------------------------------------- the files

def other_sounds(rate, n, count):
    """Sounds unlike the music for the channels a reader should not take: sines at 2, 4, 6 … kHz (at most 40 % of
    the rate), each 4.4 dB under the one before."""
    t = np.arange(n) / rate
    return [0.25 * 0.6 ** k * np.sin(2 * np.pi * min(2000 * (k + 1), rate * 0.4) * t) for k in range(count)]


def content(music, rate, channels, seconds, layout):
    """frames x channels of float32: the music loop's first seconds, laid out as the case asks."""
    n = int(round(rate * seconds))
    left, right = music[:n, 0].astype(np.float64), music[:n, 1].astype(np.float64)
    if channels == 1:
        cols = [(left + right) / 2]
    elif channels == 2:
        cols = [left, right]
    elif layout == "vorbis order":
        others = other_sounds(rate, n, channels - 2)
        cols = [left, others[0], right, *others[1:]]
    else:
        cols = [left, right, *other_sounds(rate, n, channels - 2)]
    return np.column_stack(cols).astype(np.float32)


def ogg_crc(page):
    """The CRC-32 of an Ogg page (polynomial 0x04C11DB7, not reflected, starting at 0)."""
    crc = 0
    for b in page:
        crc ^= b << 24
        for _ in range(8):
            crc = ((crc << 1) ^ 0x04C11DB7 if crc & 0x80000000 else crc << 1) & 0xFFFFFFFF
    return crc


def patch_opus_head(raw, gain_db, input_rate):
    """The file with OpusHead's output gain (Q7.8 dB) and input rate changed, and its page's CRC made again."""
    raw = bytearray(raw)
    if raw[:4] != b"OggS":
        raise SystemExit("an Opus file that doesn't start with an Ogg page: nothing recorded")
    segments = raw[26]
    length = 27 + segments + sum(raw[27:27 + segments])
    head = raw.find(b"OpusHead", 0, length)
    if head < 0:
        raise SystemExit("no OpusHead in the first page: nothing recorded")
    raw[head + 12:head + 16] = int(input_rate).to_bytes(4, "little")
    raw[head + 16:head + 18] = int(round(gain_db * 256)).to_bytes(2, "little", signed=True)
    raw[22:26] = b"\0\0\0\0"
    raw[22:26] = ogg_crc(bytes(raw[:length])).to_bytes(4, "little")
    return bytes(raw)


def id3_tags(raw, seed=3):
    """The MP3 with an ID3v2.3 tag in front (a title and a 24 KB picture of seeded bytes that hold MPEG sync words,
    as pictures do) and an ID3v1 tag at the end."""
    rng = np.random.default_rng(seed)
    picture = b"\xff\xd8\xff\xe0" + rng.integers(0, 256, 24 * 1024, dtype=np.uint8).tobytes() + b"\xff\xd9"
    frames = [("TIT2", b"\x00S3 test file"),
              ("APIC", b"\x00image/jpeg\x00\x03\x00" + picture)]
    body = b"".join(fid.encode() + len(data).to_bytes(4, "big") + b"\x00\x00" + data for fid, data in frames)
    size = len(body)
    synchsafe = bytes([(size >> 21) & 0x7F, (size >> 14) & 0x7F, (size >> 7) & 0x7F, size & 0x7F])
    v1 = b"TAG" + b"S3 test file".ljust(30, b"\0") + b"".ljust(30, b"\0") + b"".ljust(30, b"\0") + b"2026" \
        + b"".ljust(30, b"\0") + b"\xff"
    return b"ID3\x03\x00\x00" + synchsafe + body + raw + v1


def sowt(raw):
    """The little-endian AIFF-C file with its compression's tag renamed 'sowt' (libsndfile writes '42n1' for 24 bits
    and '23ni' for 32)."""
    comm = raw.find(b"COMM", 12)
    if comm < 0 or raw[comm + 26:comm + 30] not in (b"42n1", b"23ni"):
        raise SystemExit("a little-endian AIFF-C file without its compression's tag: nothing recorded")
    return raw[:comm + 26] + b"sowt" + raw[comm + 30:]


def in_wav(mp3, rate, channels):
    """The MP3's frames as the data of a WAV file of format 0x55 (MPEGLAYER3WAVEFORMAT: the WAVEFORMATEX fields, then
    the MPEG-1 Layer III id, no padding flag, a frame's bytes, 1 frame a block, LAME's delay of 1393 frames)."""
    fmt = struct.pack("<HHIIHHH", 0x55, channels, rate, 4000, 1, 0, 12) + struct.pack("<HIHHH", 1, 2, 418, 1, 1393)
    body = b"WAVE" + b"fmt " + struct.pack("<I", len(fmt)) + fmt + b"data" + struct.pack("<I", len(mp3)) + mp3
    return b"RIFF" + struct.pack("<I", len(body)) + body + b"\0" * (len(mp3) & 1)


def make_file(sf, music, path, case):
    """Writes one case's file with soundfile (and the change the case asks for)."""
    fmt, subtype, rate, channels, seconds, what = case
    if what == "text":
        with open(path, "w", encoding="utf-8", newline="\n") as fh:
            fh.write("This is a text file, not a sound.\n" * 8)
        return
    data = content(music, rate, channels, seconds, what)
    # (soundfile sets a bitrate mode only with a compression level)
    kw = {"bitrate_mode": {"vbr": "VARIABLE", "cbr": "CONSTANT"}[what], "compression_level": 0.5} \
        if what in ("vbr", "cbr") else {}
    endian = {"big": "BIG", "little": "LITTLE", "sowt": "LITTLE"}.get(what, "FILE")
    sf.write(path, data, rate, format=fmt, subtype=subtype, endian=endian, **kw)
    if what in ("cut", "id3", "opus head", "sowt", "in wav", "zeros"):
        with open(path, "rb") as fh:
            raw = fh.read()
        raw = {"cut": lambda r: r[:int(len(r) * 0.55)], "id3": id3_tags,
               "opus head": lambda r: patch_opus_head(r, 3.0, 44100), "sowt": sowt,
               "in wav": lambda r: in_wav(r, rate, channels), "zeros": lambda r: bytes(100) + r}[what](raw)
        with open(path, "wb") as fh:
            fh.write(raw)


# ---------------------------------------------------------------- what is measured

def band_filter(fc, rate, q=BAND_Q):
    """The band-pass biquad at fc (the Audio EQ Cookbook's, 0 dB at its peak), as rust\\audio's checks make it."""
    w0 = 2 * np.pi * fc / rate
    alpha = np.sin(w0) / (2 * q)
    a0 = 1 + alpha
    return [alpha / a0, 0.0, -alpha / a0], [1.0, -2 * np.cos(w0) / a0, (1 - alpha) / a0]


def bands_of(x, rate):
    """The RMS of one ear in each band below 45 % of the rate."""
    from scipy import signal
    out = []
    for fc in BANDS:
        if fc >= rate * 0.45:
            break
        b, a = band_filter(fc, rate)
        y = signal.lfilter(b, a, x)
        out.append(float(np.sqrt(np.mean(y * y))) if len(y) else 0.0)
    return out


def rms(x):
    return float(np.sqrt(np.mean(np.square(x, dtype=np.float64)))) if len(x) else 0.0


def db(v):
    return 20 * np.log10(v + 1e-12)


def measure(data, rate):
    """What a result is checked by: frames, level of each ear (dB), each 50 ms block's RMS, the bands, the CRC-32 of
    the float32 samples and the first frames."""
    from fixtures_common import num, nums
    x = np.asarray(data, dtype=np.float32)
    n, block = len(x), int(round(rate * BLOCK))
    ears = [x[:, 0].astype(np.float64), x[:, 1].astype(np.float64)]
    return {
        "frames": n,
        "level": nums([db(rms(e)) for e in ears]),
        "block": block,
        "blocks": [nums([rms(e[i:i + block]) for e in ears]) for i in range(0, n, block)],
        "bands": [nums(bands_of(e, rate)) for e in ears],
        "crc32": zlib.crc32(np.ascontiguousarray(x, dtype="<f4").tobytes()),
        "head": [[num(float(v), None) for v in f] for f in x[:HEAD]],
    }


def channel_measures(sf, path):
    """Each channel of a file of more than 2 channels as soundfile reads it (no resampling): its level and bands."""
    from fixtures_common import nums
    data, rate = sf.read(path, dtype="float32", always_2d=True)
    return {"rate": rate, "frames": len(data),
            "channels": [{"level": nums([db(rms(data[:, k]))])[0], "bands": nums(bands_of(data[:, k].astype(np.float64),
                                                                                          rate))}
                         for k in range(data.shape[1])]}


def said(e, folder):
    """An error's words, the folder taken out (as "Error opening '<name>': …"; soundfile writes the path as Python's
    repr, its backslashes doubled)."""
    words = f"{type(e).__name__}: {e}"
    for spelled in (folder + os.sep, (folder + os.sep).replace("\\", "\\\\"), folder.replace(os.sep, "/") + "/"):
        words = words.replace(spelled, "")
    return words


# ---------------------------------------------------------------- the record

def record(app, raw_dir=None, only=None):
    """Every case made and read, or with `only` (names of CASES) those alone, merged into the record kept, whose
    other cases and files stay as they are."""
    from fixtures_common import from_copy, write_fixture
    from ui import audio
    from_copy(app, audio)
    import soundfile as sf
    work = os.path.join(app.base, "audio-files")
    os.makedirs(work)
    musics = {}
    cases = {}
    names = list(CASES) if only is None else only
    for name in names:
        case = CASES[name]
        fmt, subtype, rate, channels, seconds, what = case
        if rate and rate not in musics:
            musics[rate] = audio.music_loop(rate)
        path = os.path.join(work, name)
        make_file(sf, musics.get(rate), path, case)
        with open(path, "rb") as fh:
            raw = fh.read()
        rec = {"bytes": len(raw), "file_crc32": zlib.crc32(raw), "what": what}
        try:
            info = sf.info(path)
            rec["info"] = {"format": info.format, "subtype": info.subtype, "rate": info.samplerate,
                           "channels": info.channels, "frames": info.frames}
        except Exception as e:  # (soundfile can't read it at all)
            rec["info"] = {"error": said(e, work)}
        if 2 < channels <= 8 and "error" not in rec["info"]:
            rec["each_channel"] = channel_measures(sf, path)
        rec["read_file"] = {}
        for sr in CARD_RATES + ((rate,) if rate and rate not in CARD_RATES else ()):
            try:
                data = audio.read_file(path, sr)
            except Exception as e:  # (what the app's Listen shows as "Couldn't read <name>. …")
                rec["read_file"][str(sr)] = {"error": said(e, work)}
                continue
            rec["read_file"][str(sr)] = measure(data, sr)
            if raw_dir:
                np.ascontiguousarray(data, dtype="<f4").tofile(os.path.join(raw_dir, f"{name}@{sr}.f32"))
        cases[name] = rec
        print(name, rec["bytes"], "bytes", rec["info"],
              {k: v.get("frames", v.get("error")) for k, v in rec["read_file"].items()}, flush=True)
    if "sounddevice" in sys.modules:
        raise SystemExit("the sound library was loaded (a sound device could have been opened): nothing recorded")
    import scipy
    about = {"soundfile": sf.__version__, "libsndfile": sf.__libsndfile_version__, "numpy": np.__version__,
             "scipy": scipy.__version__, "python": sys.version.split()[0], "card_rates": list(CARD_RATES),
             "bands": BANDS, "band_q": BAND_Q, "block_seconds": BLOCK}
    if only is not None:
        cases = merged(cases, about)
    total = sum(c["bytes"] for c in cases.values())
    if total >= LIMIT:
        raise SystemExit(f"the files hold {total} bytes, over {LIMIT}: nothing recorded")
    write_fixture(RECORD, {"about": dict(about, files_bytes=total), "cases": cases})
    # (the files go in only after the record: write_fixture refuses when the copy saw anything amiss)
    if only is not None:
        for name in only:
            shutil.copyfile(os.path.join(work, name), os.path.join(FILES, name + ".tmp"))
            os.replace(os.path.join(FILES, name + ".tmp"), os.path.join(FILES, name))
        print(f"{len(only)} of {len(CASES)} files recorded again, {total / 1e6:.3f} MB in all, in {FILES}")
        return
    fresh = FILES + ".tmp"
    if os.path.exists(fresh):
        raise SystemExit(f"{fresh} is left from an earlier run: send it to the Recycle Bin first")
    os.makedirs(fresh)
    for name in CASES:
        shutil.copyfile(os.path.join(work, name), os.path.join(fresh, name))
    if os.path.exists(FILES):
        from fixtures_common import recycle
        recycle(FILES)
    os.replace(fresh, FILES)
    print(f"{len(CASES)} files, {total / 1e6:.3f} MB, in {FILES}")


def merged(fresh, about):
    """The record kept with these cases made again or added, in CASES' order. Refused when the record kept was made
    with other versions or measures (record everything again then), or lacks a case of CASES or its file."""
    with open(RECORD, encoding="utf-8") as fh:
        kept = json.load(fh)
    old = {k: v for k, v in kept["about"].items() if k != "files_bytes"}
    if old != about:
        raise SystemExit(f"the record kept was made with {old}, not {about}: record every case again")
    cases = {}
    for name in CASES:
        rec = fresh.get(name) or kept["cases"].get(name)
        if rec is None or (name not in fresh and not os.path.isfile(os.path.join(FILES, name))):
            raise SystemExit(f"the record kept has no {name} or its file: record every case again")
        cases[name] = rec
    return cases


# ---------------------------------------------------------------- the time for long files (--long)

LONG = {"long-44100-2.mp3": ("MP3", "MPEG_LAYER_III"), "long-44100-2.flac": ("FLAC", "PCM_16"),
        "long-44100-2.wav": ("WAV", "PCM_16"), "long-44100-2.ogg": ("OGG", "VORBIS"),
        "long-48000-2.opus": ("OGG", "OPUS")}
LONG_SECONDS = 300


def record_long(app, folder):
    """Five-minute files (the music loop again and again) in folder, and read_file's time for each at 48 kHz (the
    fastest of 3 runs)."""
    from fixtures_common import from_copy
    from ui import audio
    from_copy(app, audio)
    import soundfile as sf
    os.makedirs(folder, exist_ok=True)
    times = {}
    for name, (fmt, subtype) in LONG.items():
        rate = int(name.split("-")[1])
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            music = audio.music_loop(rate)
            reps = int(np.ceil(LONG_SECONDS * rate / len(music)))
            data = np.tile(music, (reps, 1))[:LONG_SECONDS * rate]
            # (a second at a time: libsndfile's Vorbis writer stopped the process when handed five minutes at once)
            with sf.SoundFile(path, "w", rate, 2, subtype, format=fmt) as fh:
                for i in range(0, len(data), rate):
                    fh.write(data[i:i + rate])
        runs = []
        for _ in range(3):
            t0 = time.perf_counter()
            data = audio.read_file(path, 48000)
            runs.append(round(time.perf_counter() - t0, 3))
        times[name] = {"seconds": min(runs), "runs": runs, "frames": len(data), "bytes": os.path.getsize(path)}
        print(name, times[name], flush=True)
    if "sounddevice" in sys.modules:
        raise SystemExit("the sound library was loaded: nothing recorded")
    with open(os.path.join(folder, "python-times.json"), "w", encoding="utf-8") as fh:
        json.dump(times, fh, indent=1)


def main():
    from fixtures_common import app_copy
    args = sys.argv[1:]
    if args[:1] == ["--long"] and len(args) == 2:
        with app_copy() as app:
            record_long(app, os.path.abspath(args[1]))
        return
    raw_dir, only = None, None
    if args[:1] == ["--raw"] and len(args) == 2:
        raw_dir = os.path.abspath(args[1])
        os.makedirs(raw_dir, exist_ok=True)
    elif args[:1] == ["--only"] and len(args) > 1:
        only = list(dict.fromkeys(args[1:]))
        unknown = [n for n in only if n not in CASES]
        if unknown:
            raise SystemExit(f"not cases of this recorder: {', '.join(unknown)}")
    elif args:
        raise SystemExit(__doc__)
    with app_copy() as app:
        record(app, raw_dir, only)


if __name__ == "__main__":
    main()
