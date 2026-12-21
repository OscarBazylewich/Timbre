# S3: Listen's audio files and the playback device, decided

Spike S3 of the move (plan 3.3, T8). Measured 2026-12-20 and 2026-12-21 on this PC: AMD Ryzen 9 7940HX (as S8 names it),
Windows 11 Home 10.0.26300, Rust 1.100.1. "1.7.17" is python-final's `ui\audio.read_file` (soundfile 0.14.0 with
libsndfile 1.2.2, which brings libmpg123 and LAME for MP3, libvorbis, libFLAC and libopus 1.5.2, then SciPy 1.18.1's
resample_poly; Python 3.14.7), run in a copy of python-final. "Here" is this folder's `src\`: symphonia 0.6.1, libopus
1.6.1 through the opus crate 0.4.0 (opusic-sys 0.7.9 builds it), rubato 5.1.1 and cpal 0.18.2. The pure-Rust Opus
decoder opus-decoder 0.1.1 was measured too. Nothing made a sound and no audio device was opened: the device check is
written and compiled, and waits for the owner's yes.

## The short answer

- **MP3, FLAC, WAV, Ogg Vorbis, AIFF: symphonia 0.6.1** with the features mp3, flac, wav, ogg, vorbis, aiff, pcm,
  adpcm, caf and id3v2 (no C). At the sound card's rate, the lossless files give 1.7.17's samples bit for bit (9 of
  9), and MP3 and Vorbis differ from 1.7.17's decoders by 125 dB (MP3) and 131 dB (Vorbis) under the sound, with the
  same number of frames (the encoders' delay and padding are dropped as libsndfile drops them). An MP3 behind an ID3v2
  tag of megabytes (a cover picture), the damaged WAV lengths libsndfile mends, RF64 files (WAV past 4 GB, named
  .wav), RIFX files (big-endian WAV), A-law and µ-law in WAVEX, RF64 and CAF files, AIFF-C files of little-endian 24
  and 32-bit samples and an MP3 inside a WAV file are read as 1.7.17 reads them, though symphonia refuses them as they
  are: a few lines mend each (`mended_wav`, `mended_aifc`, the A-law and µ-law widths); BW64 files, which 1.7.17
  refused, are read too.
- **Opus: libopus, through the opus crate 0.4.0.** That is a C build (cmake and the C compiler, at build time
  only). opus-decoder 0.1.1, the pure-Rust decoder, gives the same sound within -75 dB but does not pass: a 5-minute
  file takes 58 to 68 s to read (libopus: 0.45 s), its own multichannel decoder can't read a real multichannel file,
  its samples are rounded to 16 bits, and with Rust's overflow checks on (every test build) it stops on stereo music.
  libopus gives 1.7.17's sound within -139 dB.
- **rubato 5.1.1** (its FFT resampler) for a file whose rate isn't the card's. T8 holds for all 99 resampled
  readings: each ear's level within 0.026 dB (T8: 0.1 dB), each third-octave band up to 35 % of the lower rate within
  0.15 dB. Above that, rubato keeps what 1.7.17 rolled off: tones up to 21.5 kHz come through unchanged (1.7.17:
  -0.78 dB at 20 kHz, -2.1 dB at 21 kHz), so the top band is up to 1.4 dB louder here.
- **cpal 0.18.2** on Windows' default output device in WASAPI shared mode (cpal's only WASAPI mode), 2 channels of
  32-bit float at the device's own rate. Not run: `tests\device.rs` opens the device with silence only and closes it,
  and is ignored until the owner says yes.
- **Kept with a difference:** IMA and MS ADPCM WAVs, RIFX ones too (symphonia rounds otherwise than libsndfile: the
  level within 0.026 dB, a 50 ms block up to 1.8 dB). **Not kept** (the table "Kinds that can't be kept"): GSM 6.10,
  G.721 and NMS ADPCM WAVs, GSM 6.10 and IMA ADPCM AIFF-C files (symphonia has no decoder or reader for them); Ogg
  Vorbis of more than 2 channels (symphonia 0.6.1 decodes it wrongly; a one-line fix was tried and works); Opus of
  more than 8 channels (symphonia reads Opus channel mapping families 0 and 1 only); WAV files of more than 26 channels, WAVEX and RF64 of more than 18; and through "All files (*)" only: AU and W64 files, CAF files
  of ALAC, of 8-bit samples or of more than 26 channels. Damaged headers 1.7.17 read: a rate under 1,000 Hz (1.7.17
  made it a long, slow sound, and resampling it can ask for more memory than the PC has); packets of more than 262,144
  frames (one damaged byte of a CAF header: 1.7.17 played it, and symphonia's decoder asked for 8.6 GB at once). A file
  stating more than 1,024 channels is refused before symphonia's decoder makes room for them, as 1.7.17 refused it.
  MPEG Layer I and II, and FLAC in Ogg, were not tried (soundfile can't write them).
- **A file is never read as an MP3 found inside it** unless it starts as one or is named .mp3, as libsndfile decides:
  symphonia's probe looks up to 1 MB into a file whose start it doesn't know, and found MPEG frames in the samples of
  10-second AU, W64 and RIFX files: the AU and RIFX ones were read as MP3 noise (scratch run, before this rule).
- **A sound too big for the memory left** is "Couldn't read …", as in 1.7.17 (its MemoryError), with "not enough
  memory" for the log: the sound grows and the result is reserved only in ways whose failure can be told.
- **Faults of 1.7.17 fixed:** a 6-channel Opus file played its centre channel in the right ear; a FLAC file cut short
  wasn't read at all; going from 48 to 44.1 kHz, a 23 kHz tone came through at -11 dB (folded to 21.1 kHz); a file of
  an unusual rate (44,101 Hz) played 0.002 % slow.

## How it was measured

- **The test files** (`files\`, 78 files, 1.59 MB) are made by `record_files.py` in a copy of python-final
  (`rust\tools\fixtures_common.py`): the app's own music loop (`ui\audio.music_loop` at the file's rate; mono files:
  left and right averaged) written by soundfile, 0.25 to 3 s each. WAV in 16, 24 and 32 bits, float, double,
  unsigned 8 bits, µ-law, A-law, IMA and MS ADPCM, GSM 6.10, a 4-channel WAVEX and a rate of 44,101 Hz; FLAC in 16,
  24 and 8 bits and 6 channels; Ogg Vorbis in stereo, mono and 6 channels; Opus at 48 and 16 kHz, in 6 channels, in a
  .ogg, and with its header's output gain set to +3 dB and its input rate to 44.1 kHz; MP3 at a constant and a variable
  bitrate, MPEG-2 (22.05 kHz) and MPEG-2.5 (8 kHz), and with an ID3v2.3 tag holding a 24 KB picture plus an ID3v1 tag;
  AIFF in 16, 24 and 8 bits and float (AIFF-C); AU, CAF, W64 and RF64; an empty WAV; WAV, FLAC, MP3, Vorbis and Opus
  files cut at 55 % of their bytes; a text file named .mp3. And at 8 kHz (0.25 s; 0.02 s for the files of many
  channels) or 22.05 kHz (0.5 s), the kinds of the table "Kinds that can't be kept" that soundfile writes or that are
  made from what it writes: A-law and µ-law in WAVEX, RF64 and CAF;
  RIFX in 16, 24 and 32 bits, unsigned 8, float, double, A-law, µ-law, IMA and MS ADPCM; AIFF-C of little-endian
  24-bit ('42n1', and the same renamed 'sowt') and 32-bit ('sowt') samples; an MP3 inside a WAV file (format 0x55,
  made by `record_files.py`: libsndfile can't write one) and behind 100 zero bytes (named .mp3 and .wav); G.721 and NMS
  ADPCM (16, 24 and 32 kbit/s) in a WAV; GSM 6.10 and IMA ADPCM in an AIFF-C; CAF in ALAC and in 8 bits; a 27-channel
  WAV, a 19-channel WAVEX and a 27-channel CAF. The files of more than 2 channels hold the music in their front left
  and right channels and tones in the others, so a reader that takes other channels fails. Ogg files differ at each
  recording (libsndfile draws their stream number at random), and so do the float and double ones (their PEAK chunk
  holds the time they were written); the record always matches its files.
- **The record** (`python\read_file.json`, 239 KB): for each file, at each card rate (48 and 44.1 kHz) and at its
  own rate when that is neither (nothing resampled: soundfile's own samples), what 1.7.17's `read_file` gave: the
  frames, each ear's level, each 50 ms block's RMS, the RMS in each third-octave band from 25 Hz to 20 kHz (a band-pass
  biquad of Q 4.32 run as SciPy's lfilter runs it, as `rust\audio`'s checks measure Listen's sounds), the CRC-32 of the
  float32 samples and the first frames; or the words it raised. For the files of 3 to 8 channels, also each channel's
  level and bands as soundfile reads them. The sound itself is not kept (TS-D16).
- **The checks**: `cargo test` in this folder: 27 tests and 1 ignored (the device), 1.4 s in a release build and
  1.6 s in a test build (the tests' own times, the fastest of 3 after building; 1.9 and 2.0 s with cargo's start).
  `tests\against_python.rs` holds T8's rule case by case (next section), `tests\resample.rs` the resampler's
  response, length and timing, `tests\memory.rs` the reading with little memory left and the room a damaged header
  makes, `tests\device.rs` the silent stand-in and the device. `against_python.rs` and `memory.rs`
  run under a cap of their own (`tests\common\capped.rs`: an allocator that refuses past 256 MB, or past what a check
  allows), so a reading that asks for too much fails its check instead of taking this PC's memory.
- **Files made from the test files** (MP3s behind ID3v2 tags of 0.02 to 3.07 MB, WAVs stating 1 to 1,000 Hz, WAVs
  with damaged lengths, the CAF file with its byte 40 damaged, the RF64 file named .wav, as BW64, with a chunk after
  its sound and with its true lengths in its 32-bit fields, AIFF files stating 1,024 to 65,535 channels): made and read
  by 1.7.17's `read_file` in a scratch run in a copy of python-final, as `record_files.py` runs it, and read here under
  an allocator that refused more than 1,000 MB. The tests make the same kinds of file in memory, so they aren't kept.
- **Every kind soundfile writes** in the containers the dialog reaches (scratch run, 2026-12-21): each format and
  subtype soundfile 0.14.0 lists for WAV, WAVEX, RF64, AIFF, CAF, FLAC, Ogg and MP3, in each byte order it takes
  (RIFX for WAV; '42n1' and '23ni' for AIFF-C), plus WAV, WAVEX, AIFF and CAF files of 3 to 1,024 channels: 174 files
  (11 more it refused to write: MPEG Layer I and II, MP3 inside a WAV, AIFF DWVW 12, Opus at 22.05 kHz, 1,025
  channels), written and read by 1.7.17's `read_file` at their own rates in a copy of python-final and read here; with
  59 AU, W64 and RIFX files of 10 s in every subtype, and hand-made 'sowt' AIFF-C files and an MP3 inside a WAV.
  1.7.17 read all but 2, AIFF DWVW 16 and 24 ("Internal psf_fseek() failed"), which are refused here too. Every
  other kind is read here (bit for bit where lossless; MP3, Vorbis and ADPCM as the tables above say), or is a row of
  "Kinds that can't be kept".
- **The numbers below**: `cargo run --release --example compare -- RAW` (one line per file and rate; RAW, from
  `record_files.py --raw RAW`, adds the sample-by-sample difference), `--example response` (tones through the
  resampler; 1.7.17's from the same tones through resample_poly in a scratch script), `--example time_long -- DIR`
  (5-minute files made by `record_files.py --long DIR`, which also times 1.7.17). The fastest of 3 runs, release build.

Commands: PY is the main folder's `.venv\Scripts\python.exe -X utf8`; `PY spikes\S3-audio\record_files.py` records
again (9 s). Since R19 (2026-12-21) the recorder is `rust\tools\record_audio_files_fixtures.py` and the files and
the record are in `rust\audio\tests\fixtures\`, so this folder's tests and commands name places that are gone.

## The answers

### Decoding, with no resampling on either side

| Kind | Cases | Here against 1.7.17 |
|---|---|---|
| WAV 16, 24, 32 bits, float; FLAC 16 bits (2 and 6 channels); AIFF 16, 24 bits; the empty WAV | 9, at the card's rate | The same samples, bit for bit (CRC-32 of the float32 samples). symphonia converts integers to float as libsndfile does (÷ 2^15, 2^23, 2^31) |
| WAV double, unsigned 8, µ-law, A-law, 44,101 Hz and cut; WAVEX of 4 channels; FLAC 8 and 24 bits; AIFF 8 bits and float; CAF; RF64; and the lossless kinds read mended: A-law and µ-law in WAVEX, RF64 and CAF, RIFX in 16, 24, 32 and 8 bits, float, double, A-law and µ-law, little-endian AIFF-C of 24 and 32 bits | 30, at their own rates (8 to 96 kHz) | The same samples, bit for bit |
| IMA and MS ADPCM in a RIFX file; an MP3 inside a WAV file | 3, at their own rates | As in a RIFF WAV file and as the plain MP3: the same frames, the level within 0.1 dB (ADPCM: symphonia's rounding, the same samples as the RIFF file's; MP3: another decoder) |
| MP3: constant and variable bitrate, 44.1 and 48 kHz, cut, with ID3 tags | 4 | The difference 125 to 127 dB under the sound; the same frames (LAME's delay and padding dropped by both) |
| Ogg Vorbis: stereo, cut | 2 | 131 to 132 dB under; the same frames |
| Opus (libopus): stereo, cut, in a .ogg, with its header's gain | 4 | 139 to 142 dB under; the same frames; the +3 dB gain applied as libsndfile applies it |
| Opus (opus-decoder 0.1.1, measured) | the same 4 | 75 to 80 dB under (its samples are rounded to 16 bits); the same frames |
| An ID3v2 tag with a picture before an MP3 | 1 (24 KB), and tags of 1.1 and 3 MB a test makes | The plain file's frames and samples. symphonia's ID3v2 reader (the id3v2 feature) reads past the tag. Without it the probe looked for the sound in the first 1 MB only: a tag over 1 MB (a large cover picture) was refused, where 1.7.17 read tags of 0.02 to 3.07 MB with the plain file's samples (scratch run) |

### Resampling: T8, at the other rate

99 readings were resampled on one side or both (each file at the card rate that isn't its own, and the 8 to 22.05
kHz and 96 kHz files at both). The worst over all of them:

| Measure | T8's rule (the test) | Worst here |
|---|---|---|
| Each ear's level | within 0.1 dB | 0.026 dB (MS ADPCM: the RIFX file at 8 kHz); 0.010 dB for the others (not ADPCM) |
| Each 50 ms block's level, blocks within 30 dB of the loudest | within 0.25 dB | 0.091 dB (ADPCM aside: 1.8 dB, below) |
| Each third-octave band up to 35 % of the lower rate | within 0.25 dB | 0.153 dB (a 22.05 kHz file to 48 kHz: its 6.3 kHz band) |
| The bands above ("the top") | from -0.25 to +2 dB | -0.04 to +1.39 dB (here louder) |
| Frames | 1.7.17's length | the same in all 99 |

Why the top differs: 1.7.17's resample_poly (SciPy's defaults: a Kaiser window of β 5, 10 zero crossings a side, from
memory) rolls off well before the lower rate's top; rubato's FFT resampler with a long filter keeps everything to
21.5 kHz and removes what would fold. Tones through each, level after (dB; measured, 0.5 or 1 s sines, the middle
half):

| From → to | Tone | 1.7.17 | Here |
|---|---|---|---|
| 44.1 → 48 kHz | 18 kHz | +0.02 | 0.000 |
| | 19 kHz | -0.12 | 0.000 |
| | 20 kHz | -0.78 | 0.000 |
| | 21 kHz | -2.07 | 0.000 |
| | 21.5 kHz | -2.71 | 0.000 |
| | 22 kHz | -3.0 | -59.7 |
| 48 → 44.1 kHz | 20 kHz | -0.83 | 0.000 |
| | 21.5 kHz | -3.96 | 0.000 |
| | 23 kHz (above 44.1 kHz's top: it can only fold) | -11.1 | -138.5 |
| 22.05 → 48 kHz | 10 kHz | -0.78 | 0.000 |
| 8 → 48 kHz | 3.8 kHz | -2.0 | 0.000 |

Why a quiet block differs: before a drum hit, both resamplers' filters ring a little ahead of it. A block 30 dB or
more under the loudest (a thousandth of its energy or less) is mostly that ringing, and there the two differ by up to
5 dB (the 16 kHz Opus file before a kick: -55 against -60 dB). The test leaves such blocks out.

Three settings matter (`to_rate`):
- **The filter's length**: rubato's `Fft` with one FFT per chunk of about 2,048 input frames (no sub-chunks) and the
  Blackman-Harris² window. rubato's default (sub-chunks of 256) gives a short filter whose cutoff is lower (95 % of
  the lower rate's top against 99.3 % here, by rubato's own cutoff formula).
- **An even number of blocks**: rubato's FFT works in blocks of `from / gcd(from, to)` input frames and trims half its
  FFT's output size as the delay. With an odd output size (48 → 44.1 kHz in 13 blocks, 16 → 44.1 kHz) that half is
  not whole: every sound came half a frame late (measured: the difference from 1.7.17 rose from -42 to -27 dB, and a
  click's centre sat 0.5 frame late). The chunk is now an even number of blocks; `a_resampled_click_comes_on_time`
  checks five rate pairs to a twentieth of a frame.
- **The length**: the file's frames × to / from, rounded up, in integers: resample_poly's length. 1.7.17 first
  rounded the ratio to a fraction with a denominator of at most 1000: the same for every usual rate, but a 44,101 Hz
  file was taken as 44,100 Hz (0.002 % slow, and not resampled at all on a 44.1 kHz card). Here the ratio is exact.

### Opus: libopus, not opus-decoder

| | libopus 1.6.1 (opus 0.4.0) | opus-decoder 0.1.1 |
|---|---|---|
| A 5-minute stereo file, read whole | 0.45 s (1.7.17: 0.40 s) | 58.5 s (58.5 to 68.5 s over 4 runs) |
| Its sound against 1.7.17's (libopus 1.5.2 in libsndfile) | 139 to 142 dB under | 75 to 80 dB under: 16-bit rounding |
| A 6-channel file | Read (its own multistream decoder) | Its multistream decoder refuses every packet: it reads each stream's part as a length and a packet, but every part but the last is in RFC 6716's self-delimiting framing (appendix B). A splitter of that framing, written here (`split_streams`), makes it read the file |
| Samples over full scale (loud masters) | kept (float) | clipped at ±1: it decodes to 16 bits and divides |
| With overflow checks (every test build) | — | Stops on the stereo music files: "attempt to shift left with overflow" (src\celt\vq.rs:118, a u8 mask shifted by 8 or more); without the checks the shift wraps |
| What it needs | cmake and the C compiler when building (opusic-sys builds libopus from its source) | nothing |

Why opus-decoder is slow: its FFT is a plain DFT (src\celt\kiss_fft.rs, `flat_fft_forward`: every output from every
input, with a sine and cosine in f64 for each pair), called for each channel of each 20 ms frame. Replacing that one
function with rustfft (a scratch trial, not kept) read the same file in 1.67 s with the same sound. It also carries
93 marked blocks of an AI agent's debugging code, some of which append to `.cursor\debug-bea564.log` in the working
folder; the ones read here are switched off by constants, and no such folder or file appeared.

So: plan 3.3's rule "no C build if a pure-Rust decoder passes": opus-decoder 0.1.1 doesn't pass (a minute's wait for
a song, and a crash in test builds), so libopus. If the main session wants no C build, the pure-Rust way is a patched
opus-decoder (the FFT, `split_streams`, the overflow, 16-bit samples stay) kept as a fork until upstream fixes them.

The build here: opusic-sys found cmake on PATH at `C:\ST\STM32CubeCLT_1.22.0\CMake\bin\cmake.exe` (with that
toolchain's Ninja) and MSVC's cl.exe 14.44 from Visual Studio 2022 Build Tools; libopus built in about 19 s. GitHub's
windows-latest has cmake and MSVC. On this PC cmake comes with STMicroelectronics' tools: if they go, so does the
build. A cmake of its own (Kitware's, or Visual Studio's "C++ CMake tools" part) is the owner's choice; nothing was
installed.

Decoding at 48 kHz always (Opus's own rate) is kept. libsndfile decodes at the header's input rate when Opus can (8,
12, 16 or 24 kHz) and resample_poly then resamples; decoding the 16 kHz file at 16 kHz here and resampling with rubato
lined up with 1.7.17 to the frame and came a little closer (level 0.007 against 0.009 dB, bands 0.047 against
0.052 dB), not enough to matter, so the simpler way stays. At 48 kHz this file comes out 2 frames earlier than
1.7.17's (42 µs).

### Channels

- Mono plays in both ears; stereo as it is; more channels: the front left and right. symphonia gives a file's channels
  in its own order (front left, front right, centre, LFE, rear …), whatever the file's order, so the first two are
  the front pair. For Opus the front pair is taken from the header's mapping (Vorbis's order: 3 channels L C R; 4 FL
  FR RL RR; 5 to 8 FL FC FR …).
- 1.7.17 took the first two channels in the file's order. In WAV, WAVEX and FLAC that is the front pair (same as
  here: the 4- and 6-channel files match). In Ogg (Vorbis and Opus) the second channel is the centre: 1.7.17 played
  the centre in the right ear. Here the 6-channel Opus file's ears are its front left and right within 0.001 dB and
  0.01 dB in every band.
- **Ogg Vorbis of more than 2 channels is refused.** symphonia 0.6.1 undoes Vorbis's channel coupling in the order
  the file lists it (symphonia-codec-vorbis, src\lib.rs, "Inverse Coupling"); the Vorbis I specification's 4.3.5 says
  the last step first (from memory). The 6-channel file's front left came out 0.6 dB and its front right 2.1 dB too
  loud, wrong sound. With the loop reversed (a scratch trial, one line) all six channels matched libvorbis's levels to
  0.01 dB. Stereo Vorbis has one coupling step, so its order can't matter, and it matches 1.7.17 to -131 dB.

### Files 1.7.17 couldn't read, damaged files

| File | 1.7.17 | Here |
|---|---|---|
| A text file named .mp3 | refused | refused |
| FLAC cut at 55 % | refused ("flac decoder lost sync") | the part before the cut plays (4,096 of its 11,025 frames, at its 22,050 Hz) |
| MP3, WAV, Vorbis, Opus cut at 55 % | the part before the cut | the same, the same frames |
| (scratch) Vorbis cut at 50 % | refused ("Supported file format but file is malformed") | not tried here |
| An empty WAV | no sound, "(0 s, loops)" | the same |
| Every test file cut at 16 places and with a byte changed at 16 others (2,464 tries, the check; under its cap of 256 MB) | — | each gives sound or words; none stops the program. One did before: a float WAV with a changed byte held a NaN, and rubato's FFT stopped the program ("Imaginary part of first value was non-zero"); now a sample that isn't a number is silence and none passes ±1,000,000 (`clean`) |
| (scratch) Each of the first 112 bytes of every test file and of the CAF, RF64 and BW64 files above set to 0, 1, 0x7F, 0x80, 0xFE and 0xFF (36,552 tries, 8 s, under a cap of 1 GB) | — | each gives sound or words: none stops the program, none panics |
| A CAF header stating 4,278,190,081 frames a packet: one damaged byte, the top of its frames a packet (file byte 40, 0xFF; 0x7F, 0x80 and 0x5A state 1.5 to 2.1 thousand million) | the whole sound (libsndfile reads PCM by its samples' size; scratch run) | refused, "packets of 4278190081 frames". symphonia's decoders make room for the largest packet the header states, in one allocation, before any sound: here 3.0 to 8.6 GB, and where that can't be had the program ended (exit code 0xC0000409). A file stating packets of more than 262,144 frames (`MAX_PACKET`) is now refused before its decoder is made; real files' largest packets hold 131,063 frames (a WAV of ADPCM in 64 KB blocks, the most its header allows). The 1,408 tries had missed it; a check of 34,000 found it |
| A WAV header stating 1,000,000 Hz (768,000 Hz is taken) | — | refused (a huge rate would make the resampler's blocks huge) |
| A length the file can't hold: a WAV data length of 0x7FFFFFFF (536 million frames stated in 176 KB); a FLAC total 4.3 thousand million frames too long | WAV: the whole sound, the plain file's samples (scratch run). FLAC: not run (soundfile makes room for the stated length at once, 34 GB, from its code) | the plain file's sound. No room is made for such a length before decoding (before, room for 2^26 frames, 512 MB, was asked for); the sound grows as it is read (`room`) |
| A WAV header stating under 1,000 Hz (1,000 Hz is taken) | read as a long, slow sound: a 244-byte file of 100 frames stating 1 Hz became 4.8 million frames, the 1-second test WAV stating 100 Hz 7.35 minutes | refused. Without the floor the resampler's blocks and the result grew as the rate fell: 633 MB for the 244-byte file at 10 Hz, 909 MB at 7 Hz, and at 3 Hz and 1 Hz a failed allocation ended the program (exit code 0xC0000409: a panic catch can't stop it). At 1,000 Hz the resampler takes at most 13 MB on a 48 kHz card, 203 MB on a 768 kHz one (a 1,009 Hz file) |
| WAV lengths libsndfile mends, made from the 16-bit WAV: a data length of 0xFFFFFFFF under a right RIFF length; one past the RIFF length; a LIST chunk of odd length (its entry's pad byte not counted); a RIFF length of 8 over a data length of 0 (what libsndfile writes first, so a file it never closed) | the whole sound | the same samples. symphonia refuses each ("riff: chunk length exceeds parent (list) chunk length", "wav: missing data chunk"), so a WAV it refuses is read again with its lengths mended as libsndfile mends them (`mended_wav`) |
| A data length of 0 under a RIFF length of 0 or 36 | no sound, "(0 s, loops)" | the same (symphonia refuses a RIFF length of 0; read again with it mended, the file gives no sound) |
| A header stating more than 1,024 channels: the 8-bit AIFF test file stating 1,025 or 65,535 (AIFF's count is 16 bits) | refused ("Bad channel count", scratch run); 1,024 read: 7 frames | refused before the decoder is made (`MAX_CHANNELS`); 1,024 read, 1.7.17's samples. symphonia's decoders make room for 1,152 frames of every channel at once: 75 MB for 65,535 channels of 8-bit samples, 604 MB of 64-bit ones, and where that can't be had the program ends. symphonia 0.6.1's AIFF reader counts a frame's bytes in 16 bits: an integer AIFF of 32,768 channels of 16-bit samples or more (21,846 of 24-bit, 16,384 of 32-bit) stops it with "attempt to multiply with overflow" where overflow checks are on (test builds; Rule 5's catch), and is refused here by the limit otherwise |
| An MP3 behind 100 zero bytes | read when named .mp3; refused named .wav or .bin ("Format not recognised"): libsndfile takes MPEG from a file's start or from its name | the same (`open`). symphonia's probe looks up to 1 MB into a file whose start it doesn't know, for any kind's mark |
| AU, W64 and RIFX files of 10 s whose samples hold an MPEG frame's mark by chance (24 and 32-bit; scratch run) | read as AU, W64 and RIFX | AU and W64 refused, RIFX read as its samples. Before: the AU and RIFX files of 24-bit samples were read as MP3 noise (10,368 frames), the W64 ones taken for MPEG Layer I or II. An MPEG stream is taken only from a file that starts as one or is named .mp3, and RF64, BW64 and RIFX files are read mended at once (`mended_first`) |

### Kinds that can't be kept

Each kind below that 1.7.17 read and this reading refuses has a test file and its refusal checked
(`files_1_7_17_couldnt_read_and_the_kinds_this_reading_leaves_out`); each kind kept by a mend has its samples checked
against 1.7.17's (`kinds_symphonia_refuses_are_read_mended_as_1_7_17_reads_them`).

| Kind | 1.7.17 | Here | Why |
|---|---|---|---|
| GSM 6.10, G.721 and NMS ADPCM (16, 24 and 32 kbit/s) in a WAV, RIFX too; GSM 6.10 in an AIFF-C | read | refused | symphonia has no decoder for them; each is a codec of its own to write |
| IMA ADPCM in an AIFF-C ('ima4', Apple's) | read | refused | symphonia's AIFF reader doesn't know 'ima4'. Its CAF reader and ADPCM decoder do, so the file rewritten as a CAF file would read: not done, a second container to write for a rare kind |
| Ogg Vorbis of more than 2 channels | read (the centre in the right ear) | refused | symphonia 0.6.1 decodes it wrongly (above) |
| Opus of more than 8 channels (channel mapping family 255, as libsndfile writes them) | read | refused ("unexpected end of file") | symphonia-common 0.6.1's OpusHead::read takes channel mapping families 0 and 1 only, so the Ogg reader makes no track; 1 to 8 channels are read. Found by the fourth verify, not recorded as a test file here: R19 records one and lists it among the kinds left out (main session, 2026-12-21). Ambisonic Opus (families 2 and 3) not tried: soundfile can't write it |
| WAV of more than 26 channels; WAVEX and RF64 of more than 18; CAF of more than 26 (27 to 1,024 tried) | read (its first 2 channels) | refused | symphonia gives each channel a speaker's place and knows 26 (18 in a WAVEX channel mask). Copying out a file's first two channels before reading would keep them: not done, rare for music. With overflow checks on (test builds), symphonia 0.6.1 stops on a WAVEX file of 32 channels or more ("attempt to shift left with overflow", symphonia-format-riff's wave\chunks.rs:690); a release build refuses it ("riff: block size is 0"); Rule 5's panic catch covers the first |
| AU (.au), W64 (.w64) | read; their names only through "All files (*)" | refused | symphonia has no reader for them |
| CAF in ALAC (16, 20, 24, 32 bits) | read, through "All files (*)" only | refused | needs symphonia's alac feature (one crate more) and two mends of the file: symphonia 0.6.1's CAF reader reads on past the data chunk when libsndfile's pad byte follows it ("unexpected end of file"), and doesn't skip the unused end of a packet table. With both done in a scratch trial, the 16, 20 and 24-bit files read bit for bit; not done, a rare kind behind "All files" |
| CAF in 8 bits | read, through "All files (*)" only | refused | symphonia's CAF reader has no 8-bit PCM |
| RF64, named .wav (its usual name: the "Audio" filter lists it) or .rf64 | read | **kept**: read as WAV, the same samples, in each kind libsndfile writes (PCM, float, A-law, µ-law) | symphonia has no reader for it; with its first tag and its ds64 chunk renamed (RIFF, JUNK) and its data length taken from ds64, it is a WAV file (`mended_wav`) |
| BW64 (the ITU's RF64), named .wav | refused ("Format not recognised", scratch run) | **read**, as RF64 | the same file as RF64 but its first tag |
| RIFX (a WAV file whose numbers are big-endian), named .wav | read | **kept**: the same samples in 8, 16, 24 and 32 bits, float, double, A-law and µ-law; IMA and MS ADPCM alike, as in a RIFF file | symphonia has no reader for it; its lengths, its fmt chunk's numbers and its samples turned little-endian make it a RIFF file (`mended_wav`, `riff_fmt`) |
| A-law and µ-law in a WAVEX, RF64 or CAF file | read | **kept**: the same samples | symphonia 0.6.1 takes WAVEX's µ-law sub-format for an unknown one (it looks for 4 where Microsoft's is 7), and its WAVEX and CAF readers state these samples as 8 bits, which its own decoder refuses: the fmt chunk is made the plain one (`plain_law_fmt`), and the width left to the decoder |
| AIFF-C of little-endian 24 and 32-bit samples ('sowt', and libsndfile's '42n1' for 24 bits) | read | **kept**: the same samples | symphonia reads 'sowt' at 16 bits only and has no '42n1': the samples turned round make the big-endian file it reads (`mended_aifc`) |
| An MP3 inside a WAV file (format 0x55) | read, as the MP3 | **kept**: the plain MP3's reading | symphonia's WAV reader has no MPEG; the data chunk alone is the MP3 |
| CAF in PCM, float, A-law and µ-law | read, through "All files (*)" only | **kept** (the caf feature): the same samples | |
| IMA and MS ADPCM in a WAV | read | **kept** (the adpcm feature), alike: level within 0.026 dB, bands within 0.1 dB, a 50 ms block up to 1.8 dB | symphonia's IMA decoder multiplies where the IMA reference adds shifted steps, and its MS decoder divides by 256 where the reference shifts by 8 (libsndfile's as the references, from memory): each sample rounds a little otherwise, and the difference grows within a block (up to 0.0096, -40 dBFS) |
| MPEG Layer I and II (.mp2, or in a .mp3); FLAC in Ogg | read | not tried | soundfile can't write them; symphonia reads MPEG Layer I and II with its mp1 and mp2 features |
| libsndfile's other kinds (PAF, SVX, NIST, VOC, IRCAM, MAT4/5, PVF, XI, HTK, SDS, AVR, WVE, MPC2K, SD2) | read, through "All files (*)" only | refused | not tried; symphonia has no reader for them |

The file dialog's "Audio" filter lists *.mp3 *.flac *.wav *.ogg *.opus *.aiff *.aif (EW-L13). Through those names
1.7.17 read every kind soundfile writes in WAV, WAVEX, RF64, AIFF, FLAC, Ogg and MP3 (the scratch run of every kind,
above). Here every one is read, with 1.7.17's samples where lossless, but GSM 6.10, G.721 and NMS ADPCM in a WAV,
GSM 6.10 and IMA ADPCM in an AIFF-C, Ogg Vorbis of more than 2 channels, Opus of more than 8 channels, and WAV
files of more than 26 channels (WAVEX and RF64: more than 18). Listen's words for a refused file stay "Couldn't
read <name>. Use an MP3, FLAC, WAV, or OGG file." (EW-L12).

### Time and memory

Five-minute files of the music loop, read whole and brought to 48 kHz (this PC, release build, the fastest of 3):

| File (5 min, stereo) | Here: decode + resample = in all | 1.7.17 |
|---|---|---|
| WAV 16 bits, 44.1 kHz (52.9 MB) | 0.06 + 0.15 = 0.21 s | 0.30 s |
| FLAC 16 bits, 44.1 kHz (14.9 MB) | 0.13 + 0.15 = 0.27 s | 0.43 s |
| MP3, 44.1 kHz (3.7 MB) | 0.16 + 0.15 = 0.31 s | 0.42 s |
| Ogg Vorbis, 44.1 kHz (3.2 MB) | 0.17 + 0.15 = 0.32 s | 0.53 s |
| Opus, 48 kHz (4.6 MB), libopus | 0.44 s, no resampling | 0.40 s |
| the same, opus-decoder 0.1.1 | 58.5 s | |

Memory: the result at 48 kHz holds 8 bytes a frame, 115 MB for 5 minutes. The decoded sound (106 MB at 44.1 kHz) and the
result live together while resampling: 221 MB at the peak for the 5-minute WAV (measured with a counting allocator).
rubato writes straight into the result's memory. The decoded sound's room is made once, before the first packet, for the
length the file states, when the file's size can hold that many frames (`room`: PCM at its samples' size, ADPCM at 4
bits a sample, a compressed file at 32 frames a byte at most). Measured on the first 45 test files: room for exactly
their frames, 312 frames more (Opus's pre-skip) for the Opus files, the uncut length for the cut MP3, FLAC, Vorbis and
Opus files; the cut WAV's length passes its end, so its sound grew. A length the file can't hold, a damaged one, makes
no room, and the sound grows as it is read.

A sound too big for the memory left is a reading failure, as 1.7.17's MemoryError was ("Couldn't read <name>. …"; "not
enough memory" for the log). An allocation that fails ends the program and can't be caught, but a reservation that fails
can be told: the decoded sound grows with try_reserve (`grow`), and the result at the card's rate, or the copy handed on
at the file's own rate, is reserved with try_reserve_exact. Measured under a counting allocator that refuses past a cap,
the 5-minute WAV: under 210 MB, the decoding fit (159 MB with the file's bytes) and the result's 115 MB was "not enough
memory" (before, the program ended there); under 126 MB, the decoding was. `tests\memory.rs` reads five cases with less
memory than they need (decoding mono and stereo, which take two ways, resampling, Opus, and the copy at the card's
rate). Not covered: rubato's own buffers (measured: 0.2 to 0.8 MB at the usual rates, about 10 MB for an odd rate such
as 44,101 Hz, and about 200 MB for the oddest pair the rates' floor and ceiling allow, a 1,009 Hz file on a 768 kHz
card) and symphonia's own room for a packet: at most 262,144 frames (`MAX_PACKET`) of at most 1,024 channels
(`MAX_CHANNELS`), both checked before its decoder is made. A header can state up to 65,535 channels (AIFF's count is 16
bits; symphonia's WAV and CAF readers refuse more than 26 themselves), and the decoder makes room for 1,152 frames of
each at once: 604 MB of 64-bit samples, which ended the program where the memory wasn't free; 1.7.17's libsndfile
refused more than 1,024 channels ("Bad channel count"), and so does this reading now (`tests\memory.rs`: a file stating
65,535 channels holds under 1 MB more at its peak, 77 MB without the limit). A WAV, RF64, RIFX or AIFF-C file read again
(mended) is held whole while it is decoded: its bytes besides its sound. The rates' floor and ceiling keep a short file
from asking for much (the result is at most 48 times the decoded sound on a 48 kHz card); only hours of sound can, and
plan 6.2 keeps files unlimited in size, as today.

### The device (cpal 0.18.2), from its code; not run

- **Shared mode only**: cpal's WASAPI host always initializes the audio client with AUDCLNT_SHAREMODE_SHARED, with
  AUTOCONVERTPCM and SRC_DEFAULT_QUALITY for output streams (src\host\wasapi\device.rs,
  `build_output_stream_raw_inner`). So a stream of 2 channels of f32 at the mix format's rate is always accepted;
  Windows' audio engine maps them to the device's channels. cpal sets no speaker positions (KSAUDIO_SPEAKER_DIRECTOUT).
- **The rate**: `default_output_config()` reads the mix format (GetMixFormat): its rate is the device's default format
  in Windows' sound settings (from memory), the rate everything is made at (EW-A02). When it can't be asked, 48 kHz,
  as 1.7.17.
- **The default device**: cpal opens "the default output" through ActivateAudioInterfaceAsync on Windows' default
  render device interface, waiting as long as the open's timeout says (none: forever; `open` gives 5 s). A change of
  Windows' default device while playing reaches the error callback as StreamInvalidated (DeviceNotAvailable when no
  device is left). Whether the sound itself moves to the new device can't be told without the device: cpal's own
  comment says WASAPI never rebinds the client; that Windows moves a stream opened through the default device
  interface is from memory of Microsoft's documentation. Plan 6.2: not followed today; the next Play takes it.
- **A failure while playing** (the device unplugged): GetBuffer fails, cpal tells the error callback and ends its
  thread; no more blocks are asked for.
- **Threads**: cpal runs the callback on a thread of its own (cpal_wasapi_out). Before each callback it fills the
  buffer with silence, so a block the renderer leaves alone is silent. The block's size is what WASAPI has room for
  (it varies). `Stream` is Send and Sync; dropping it ends and joins cpal's thread, which then drops the callback.
- **COM**: every cpal call initializes COM on the calling thread as single-threaded (STA), kept for the thread's
  life (src\host\com.rs).
- **Words**: cpal's errors print their own message, else a sentence for their kind ("The requested device is
  temporarily busy. Another application or stream may be using it."). 1.7.17 showed PortAudio's words there
  ("Couldn't open playback device: Error querying device -1" with no device). Here, with no default output device:
  "Couldn't open playback device: No default output device" (a new text).
- **The check** (`tests\device.rs`, ignored: "opens this PC's playback device, silence only: run with the owner's
  yes"): the host is WASAPI, the device's rate can be asked, the stream opens at it, asks for 0.2 s of silence, stays
  fine, closes, and the renderer comes back from cpal's thread. To run it, after the owner's yes:
  `cargo test --release --test device -- --ignored` in this folder. It plays nothing but zeros.

## Where 1.7.17 can't be matched, and what to do

| Case | 1.7.17 | New app | Proposal |
|---|---|---|---|
| The top of a resampled file (above 35 % of the lower rate) | rolled off: -0.78 dB at 20 kHz, -3 dB at the lower rate's top | kept to 21.5 kHz | Keep (for the owner's list: a resampled file keeps its top octave) |
| A 23 kHz tone from 48 to 44.1 kHz | folded to 21.1 kHz at -11 dB | removed | Keep (a fault of 1.7.17 fixed) |
| A file at an unusual rate (44,101 Hz) | its ratio rounded: 0.002 % slow | exact | Keep |
| Ogg files of more than 2 channels | front left and centre | Opus: front left and right; Vorbis: refused | Keep for Opus (a fault fixed); for Vorbis, refuse until symphonia fixes the coupling order, or carry the one-line fix (main session) |
| A cut FLAC | refused | the part before the cut | Keep |
| IMA and MS ADPCM | libsndfile's rounding | symphonia's: alike, not the same | Keep (T8's level and spectrum hold) |
| GSM 6.10, G.721 and NMS ADPCM WAVs; GSM 6.10 and IMA ADPCM AIFF-C files; Opus files of more than 8 channels; WAV files of more than 26 channels (WAVEX and RF64: 18); AU, W64, and CAF in ALAC, 8 bits or more than 26 channels | read | refused | Accept (rare; AU, W64 and CAF by their own names only through "All files"); the table "Kinds that can't be kept" says what would keep each |
| BW64 named .wav | refused ("Format not recognised") | read, as RF64 | Keep (a file 1.7.17 couldn't read) |
| A file stating a rate under 1,000 Hz (a damaged header) | a long, slow sound | refused | Keep (sound files are made at 8,000 Hz and up, a few old ones at 4,000 to 6,000 Hz, from memory; under 1,000 Hz the memory grows past what a PC has and ends the program) |
| A file stating packets of more than 262,144 frames (a damaged CAF header) | the whole sound | refused | Keep (CAF only through "All files"; symphonia's decoder makes room for one such packet at once, 3.0 to 8.6 GB for one damaged byte, and the program ended where that couldn't be had) |
| Opus | float, libopus 1.5.2 | float, libopus 1.6.1 | Same within -139 dB |
| A 16 kHz Opus file | decoded at 16 kHz, resampled | decoded at 48 kHz | Keep (2 frames earlier at 48 kHz; the level within 0.01 dB, the bands within 0.06 dB up to 5 kHz) |
| No playback device | "Couldn't open playback device: Error querying device -1" | "…: No default output device" | New words for the owner |

## Rules for R19

1. **Dependencies** (asked of the main session; rust\Cargo.toml's `[workspace.dependencies]`):
   - symphonia 0.6.1, default-features off, features `mp3, flac, wav, ogg, vorbis, aiff, pcm, adpcm, caf, id3v2`
     (adpcm, caf and id3v2 are new to the list; id3v2 adds no crate to Cargo.lock).
   - `opus = "0.4.0"` (new) in place of `opus-decoder`. It brings opusic-sys 0.7.9 and, to build, cmake 0.1.58 and a
     C compiler: plan 1.3's table and G3's runner need a line on that (GitHub's windows-latest has both).
   - rubato 5.1.1 (default features: its FFT resampler) and cpal 0.18.2 (default features), as listed.
   - Nothing else: rubato re-exports audioadapter-buffers (`rubato::audioadapter_buffers`).
2. **`rust\audio\src\files.rs`** from `src\files.rs`, with libopus only: drop `OpusRate`, `OpusEngine`, `OpusWay`,
   `RustOpus`, `split_streams`, `self_delimited` and `length`, and decode Opus with `Libopus` at 48 kHz. Keep as they
   are: the Vorbis refusal of more than 2 channels (with its reason), `clean`, `MIN_RATE` and `MAX_RATE` (checked in
   the decoding and in `to_rate`), `MAX_PACKET` and `MAX_CHANNELS` (checked before the decoder is made, whatever the
   kind: the channels counted from the codec's parameters, more than 1,024 refused as 1.7.17 refused them), the
   A-law and µ-law widths left to the decoder, `shrink_to_fit`, the cut and damaged-packet rules of `next_packet`,
   the MPEG rule of `open` (an MPEG stream is taken only from a file that starts as one, or an ID3v2 tag, or is named
   .mp3), the mended reading (`decode_mended`, `mended`, `mended_wav` with RF64, BW64, RIFX (`riff_fmt`), WAVEX
   A-law and µ-law (`plain_law_fmt`) and an MP3 inside a WAV, `mended_aifc`; an RF64, BW64 or RIFX file is read
   mended at once (`mended_first`), any other only after symphonia refused it, and only a file that starts as a WAV or
   AIFF-C file is read whole), the chunk of an even number of blocks, `process_all_into_buffer` into the result, and
   the length in integers. `to_rate` may take the sound by value, so a file at the card's rate is handed on rather
   than copied (here it copies: 13 ms and 115 MB for 5 minutes).
   The memory rules, so a sound too big for the memory left is "Couldn't read …" and never the end of the program:
   - never make the sound or the result bigger with an allocation that can't fail (`vec!`, `extend` or `push` past
     the room, `clone`, `collect`, `resize` past the capacity): grow the decoded sound with try_reserve (`grow`),
     reserve the result at the card's rate and the copy at the file's own rate with try_reserve_exact, and on failure
     return `NOT_ENOUGH_MEMORY` ("not enough memory", for the log);
   - reserve the length the file states only when the file's size can hold that many frames (`room` and
     `coded_bits`: PCM at its samples' size, ADPCM at 4 bits a sample, a compressed file at 32 frames a byte at most),
     so a long file's sound is made once and a damaged length makes no room; a reservation that fails isn't the
     reading's failure (the stated length may be a damaged one that fits): the sound grows as it is read.
3. **What it gives the engine**: `audio::Frames` (`Vec<[f32; 2]>`) at `engine.rate()`, handed over as
   `Source::File(Arc<Frames>)` (R18's note).
4. **Words** (EW-L12, EW-L13): any error of reading, "not enough memory" too, is "Couldn't read <name>. Use an MP3,
   FLAC, WAV, or OGG file." on the file row (the error's own words go to the log); a file read is "<name> (N s,
   loops)" with N rounded as Python's `round(len / rate)` (half to even: 2.5 s is "2 s").
5. **Threads**: read a file off the window's thread; a file chosen while another loads wins (a number per choice, the
   older answer dropped: EW-L13); catch a panic around the read (plan 2.1 does it for every command; the damaged-file
   test found one panic here, now gone, and others may hide in the readers: symphonia 0.6.1 stops on a WAVEX file of
   32 channels or more, and on an integer AIFF of 32,768 16-bit channels or more, where overflow checks are on, as in
   every test build).
6. **`rust\audio\src\device.rs`** from `src\device.rs`: `default_rate()` at the first Play or file (EW-A02), 48 kHz
   when it fails; `open(renderer, engine.rate())` with 2 channels of f32, `BufferSize::Default` and the 5 s activation
   wait; the `HandBack` guard, so the renderer comes back on close and on a failed open; the error callback only
   stores the state in an atomic. Every cpal call from one thread of R19's own, never from Tauri's pool threads or a
   thread winsys uses for COM (cpal makes its caller's COM single-threaded for good). `default_rate()` waits as long
   as Windows takes to hand over the device: cpal 0.18.2 gives that ask no time limit (`default_output_config` asks
   with none), unlike the open's 5 s.
7. **The poll** (R18's note: the marker's 10 a second) also reads `Playing::state()`: `Failed` stops as Stop does,
   without the fade (the stream has ended), and sends `audio-state {playing: false, error}`; `DefaultChanged` does
   nothing (plan 6.2: the next Play opens the new default).
8. **Stop** (EW-A13, R18's note): `engine.fade_out()`, wait for `faded()` up to 0.25 s, then 30 ms, then
   `Playing::close()`; `Some(renderer)` goes to `engine.give_back`; `None` (cpal's thread didn't let it go within
   1 s) leaves `take_renderer()` to make a new one at the next Play.
9. **A failed open** (EW-L39): the box "Listen" with "Couldn't open playback device: <words>", the button back to
   Play, the renderer back to the engine. "No default output device" is a new text for the owner's list.
10. **Tests**: the silent stand-in (`Silent`) everywhere; no test makes a sound. The device check keeps its ignore
    label word for word and runs only after the owner's yes. Port `tests\against_python.rs` (T8's rule and its
    tolerances, the lossless files bit for bit at their own rates, the 6-channel Opus file, the gain, the kinds kept
    by a mend and the kinds left out, the damaged files with the damaged CAF packet size, the ID3v2 tags over 1 MB,
    the rates' floor, the channels' limit, the mended WAV lengths, RF64 and BW64, the MPEG rule, RF64 and RIFX read
    as their own samples), `tests\memory.rs` and `tests\resample.rs` into `rust\audio\tests`, with
    `tests\common\capped.rs` (the capped allocator, declared in each test binary that wants it: `memory.rs`'s checks
    need it, and under it `against_python.rs`'s damaged files can't take the PC's memory), and with the files and the
    record as fixtures (TS-D16): `record_files.py` moves to `rust\tools\record_audio_files_fixtures.py` writing
    `rust\audio\tests\fixtures\files\` (1.59 MB of files and the 239 KB record; plan 6's O2 rule on large fixtures is
    the main session's call).
11. **Owner checks** (asked first): the device test, once; and, if wanted, a change of Windows' default device while
    playing, to see whether the sound stays on the old device or moves.

## Files here

- `src\files.rs`: the reading (symphonia, libopus, and opus-decoder as measured), `src\device.rs`: the device and
  the stand-in; `src\lib.rs`.
- `tests\against_python.rs`, `tests\resample.rs`, `tests\memory.rs`, `tests\device.rs`, `tests\common\mod.rs` (the
  record and the measures, as the recorder measures) and `tests\common\capped.rs` (the capped allocator).
- `examples\compare.rs`, `examples\response.rs`, `examples\time_long.rs`: the numbers above.
- `record_files.py`, `files\` (78 files, 1.59 MB) and `python\read_file.json` (239 KB): moved by R19 to
  `rust\tools\record_audio_files_fixtures.py` and `rust\audio\tests\fixtures\` (with a 9-channel Opus file added).
