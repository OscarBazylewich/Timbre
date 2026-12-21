# S4: reading text from pictures in Rust, decided

Spike S4 of the move (plan 3.3). Measured 2026-12-20 on this PC: AMD Ryzen 9 7940HX, Windows 11 Home 10.0.26300,
Windows' text reader for English (en-US), with other agents building on the PC at the same time. "1.7.17" is
python-final's app (app\ui\ocr.py with the winrt packages 3.2.1; Python 3.14.7, NumPy 2.5.3, SciPy 1.18.1, PySide6
6.11.2); "here" is the windows crate 0.101.0 with Rust 1.100.1.

## The short answer

- **The new app reads the tracer's labels with Windows' own reader exactly as 1.7.17 does.** Every picture that
  1.7.17's tracer gave the reader on the sample graph, 92 in all (29 of them with words, 167 words), is read here
  into the same words with the same boxes, to the last bit. They are the label read's 3 parts, the automatic read's
  63 and 26 more: the automatic read's ways of preparing a part ("treatments") on the sample's own labels.
- The label read's parts are made here byte for byte too: the enlargement before reading is SciPy's zoom, ported
  (`src\region.rs`, checked on the 3 parts and on 300 seeded pictures). So read_region's words come out as
  1.7.17's: the words from which 1.7.17's label read made "Detected labels: dB +90 to +40; 10 frequency labels
  match the grid." (that step is R20's port; the spike stops at the words).
- It is small: `src\lib.rs` (the rules around a read) and `src\winrt.rs` (the calls to Windows), about 200 lines
  with their comments, on the windows crate's six WinRT features. Nothing is installed (1.7.17 uses seven winrt
  packages).
- It is a little faster: the 92 reads take 0.48 to 0.50 s here against 0.55 to 0.59 s in 1.7.17, timed in turns
  (6 rounds each).
- 1.7.17's rules hold and were measured from both sides: one read at a time, a picture under 40 px padded, the
  tracer's 9,000 px side (Windows refuses more than 10,000), and the "unavailable" words when Windows has no reader.
- **The choice**: Windows' own reader (Windows.Media.Ocr) through the windows crate 0.101.0, as `src\winrt.rs` calls
  it; one reader for the whole app, with its lock and padding, as `src\lib.rs` has them (R17 takes both); and the
  tracer's read_region with this port of SciPy's zoom (R20 takes `src\region.rs`). No other reader was needed: the
  words are already exactly 1.7.17's.

## How it was measured

- **The record** (`python\`, 1.25 MB): `record_reads.py` works in a copy of python-final
  (`rust\tools\fixtures_common.py`), with Qt's offscreen platform loaded before the reader (AGENTS.md's trap). It
  draws the sample graph (trace_window.sample_image, through rgb_of) and runs 1.7.17's own code on it, with
  ui\ocr.words as the reader:
  - the label read as the tracer's window makes it (Tracer.load, read_labels, use_labels): each read_region call;
  - the automatic read (trace_core.auto_read): each read_strip call (133 calls, 63 different pictures). On the
    sample it finds the Hz labels but no dB labels: it looks inside the plot, where websites put them;
  - read_strip's treatments on the sample's own labels: the Hz row with each of TREATMENTS, the dB column left of
    the plot with each of TREATMENTS, and the 90 and 60 dB labels each by itself with LABEL_TREATMENTS and
    SHARP_TREATMENTS, 3 copies side by side;
  - 300 seeded pictures through SciPy's zoom as read_region calls it;
  - Windows' edges: a picture under 40 px, a side of 10,000 and 10,001 px, two reads at the same time.
  Each picture given to the reader is read 3 times (each time the same words, the times kept). `reads.json` keeps,
  for each part, the part, the scale or treatment, the picture's size, CRC-32 and Adler-32, and the words; the
  pictures that the spike can't make itself are kept as PNG (`auto-*.png`, `treated-*.png`). Recorded twice: the
  same words, boxes and pictures, byte for byte; only the times differ.
  Qt's offscreen platform must be told where Windows' fonts are (QT_QPA_FONTDIR, as the tests do): without it the
  sample graph has no text at all, and the first recording read nothing.
- **The checks**: `cargo test` in this folder, 10 tests (about 1 s; 92 live reads). `tests\against_python.rs`
  holds the record's checks: the pictures made here are 1.7.17's, the zoom is SciPy's, and the reader gives 1.7.17's
  words. `tests\reader.rs` holds the reader's own rules: one read at a time, padding, Python's strip, the
  unavailable words, Windows' side limit, the 9,000 px part. The checks that need Windows' reader are said as
  skipped, with the reason, where Windows has none (tried by standing in a language without a reader).
  Four faults planted in turn were each caught: a zoom rounding 0.499 in place of 0.5, the black last row of
  SciPy's zoom left out, no lock (the stand-in and the live check both failed), the colours in RGB order.
- **The measurements**: `cargo run --release --example measure` prints the times, the edges, two reads at once,
  and how much a picture may change before its words do, next to 1.7.17's.

Commands, from this folder: PY is the main folder's `.venv\Scripts\python.exe -X utf8`; `PY record_reads.py`
records again (15 s); `cargo test`; `cargo run --release --example measure`.

## The answers

| Question (plan 3.3, S4) | 1.7.17 | Here |
|---|---|---|
| The same words as Python's reader on the recorded parts? | - | Yes, all 92 pictures: the same words in the same order, the same boxes to the last bit. Windows gives each box in 32-bit numbers; both add them up in 64 bits (x1 = x + width). Words of only white space are left out and the others lose it at their ends, by Python's strip (`base::words::strip`). |
| Time per read | 1.4 to 32 ms, median about 6 ms; the 92 reads 0.55 to 0.59 s | 0.5 to 40 ms, median about 4.5 ms; the 92 reads 0.48 to 0.50 s. Each picture read 3 times, the fastest kept; the two timed in turns, 6 rounds each (with the PC busier: 0.53 to 0.59 s here, 0.62 to 0.72 s in 1.7.17). The largest part (5,232 x 382 px, 12 words) takes 35 to 40 ms here, 31 to 32 ms in 1.7.17: turning it into Windows' picture takes 4 to 5 ms of it here. Making an engine takes 0.2 to 0.5 ms in both; 1.7.17's first one 17 ms, as it loads the winrt packages |
| One read at a time | ocr.words' lock. Without it, of two reads at the same time on one engine one fails, every time (3 of 3): "[WinError -2147467260] Another RecognizeAsync operation is already running!" | The reader's lock. Without it, the same failure, every time (3 of 3), in the same words. With it, 6 threads at once: each read gives its 98 words, one after the other (0.53 to 0.60 s for six reads of 86 to 120 ms) |
| Pictures under 40 px padded | Padded with the edge colour (rows below, columns at the right: NumPy's pad, mode "edge") | The same, byte for byte. Measured why: Windows refuses no small picture (white ones of 1 x 1 to 39 x 100 px: no error), but it read no word in the small one with a word that was tried: the sample's "90" label at its own size (36 x 24 px) reads as nothing, padded to 40 x 40 as "90" (both) |
| A 9,000 px side limit | read_region makes a part over 9,000 px smaller to fit (trace_core.OCR_SIDE); read_strip keeps its parts under 6,000 px | Windows' own limit is 10,000 px (OcrEngine.MaxImageDimension); 10,000 is read, 10,001 refused with "[WinError -2147024809] Image dimensions are too large! Check MaxImageDimension for maximum allowed image dimensions." (both). region.rs makes a 300 x 12,000 part 225 x 9,000, as 1.7.17 does |
| The "unavailable" words when there is no reader | "Windows OCR unavailable. In Windows Settings > Time & language > Language, add English with Optical character recognition." when Windows answers no engine; Windows is asked again at the next read | The same words, the same asking again. Tried live: a reader for the language "qaa" (kept for private use: Windows has none) says them at each read, and asked Windows twice for two reads; a reader that has its engine asked once for six reads |

More that the spike found:
- **No Qt-first trap.** The trap of AGENTS.md (Windows' reader started before Qt crashes Python) is a Python one:
  the new app has no Qt. The recorder still loads Qt first, as it runs 1.7.17's code.
- **Threads.** The windows crate starts COM on a worker thread by itself (a multithreaded apartment), so the reader
  works from any worker thread, with no set-up. The engine and the reader can be shared between threads (the
  windows crate marks the engine Send and Sync).
- **Windows' errors in 1.7.17's words.** An error of Windows reaches the tracer as "[WinError <code>] <Windows'
  words>", as Python's OSError printed it (the side limit above: the same text). So the tracer's notes show the
  same words.
- **1.7.17's SciPy zoom has a quirk that is kept.** When the place of the last new pixel lands past the last old
  one by a rounding, SciPy makes that row or column black. 14 of the 300 seeded pictures have it. The port does the
  same: the reader gets 1.7.17's pictures.

## What else was tried

- **An engine for each thread** (not taken). Two engines read at the same time without an error: two reads of the
  2,400 x 1,440 picture took 91 to 109 ms, one alone 86 to 120 ms. Only the automatic read could gain: its reads
  take about 0.5 s of a read of several seconds. 1.7.17 reads one at a time; so does this. R22 may measure it.
- **A zoom "a level off"** (not needed, but worth knowing for R20 and R22). On the label read's 3 parts: a zoom
  that samples at pixel centres, as most picture libraries do, kept every text and moved some boxes slightly;
  every value 1 lighter did the same; values 1 up and down in a checkerboard changed nothing. On the 89 other
  pictures the checkerboard kept every text and moved boxes in 6. So the words survive small differences in the
  pixels; an exact port keeps the boxes exact too, and lets fixtures be compared byte for byte.
- **Windows' picture filled in place** (not tried). Writing straight into the SoftwareBitmap's buffer would save one
  copy, through unsafe code. The copy and the conversion cost 4 to 5 ms of the largest read and about 1 ms of a
  usual one.

## Where it can't hold

- **Exact boxes on another Windows.** The record is this PC's Windows (10.0.26300). Another Windows version may
  bring another reading model, so other boxes, or now and then another word (not measured: one PC). The checks here
  compare exactly, which holds on this PC. A live check meant for any PC compares the texts, or the label read's
  result.
- **Windows without the reader at all** (not measured: no such PC). On a Windows where the reader's class isn't
  there, Windows' answer is an error, not "no engine". It is shown as Windows' words in 1.7.17's form, as 1.7.17
  would show it (read from its code, not run).
- **1.7.17's other unavailable words go.** "Windows OCR components are missing. Reinstall the app." is said when
  the winrt packages are missing. The new app has no packages to miss: these words can't come up. That is a text
  removed, not a new one (inventory 5, TR-536).
- **The sample graph's picture.** python\sample.png is the sample as Qt's offscreen platform draws it with
  Windows' fonts, as 1.7.17's tests draw it. 1.7.17's window draws it with Windows' own font engine, which smooths
  the letters a little differently (not compared). Plan 6.2 ships the sample as a PNG recorded once from
  python-final: whoever records it chooses which, and the label read reads the offscreen one as shown here.
- **Two refusals are new words, never seen.** A picture whose bytes don't fill its size ("a picture of W x H pixels
  has N bytes, not M") and a side too large to count ("a picture of W x H pixels is too large") are refused in
  words. Neither can come from the tracer: both would be a fault of the code. A picture of no pixels gives no
  words; in 1.7.17 it was an error of NumPy. The tracer never asks: its parts are 8 px or more.

## Rules for R17 and R20

R17 (winsys's text reader, `rust\winsys\src\ocr.rs`):
1. Take `src\winrt.rs` and the reader of `src\lib.rs` as they are: `Reader<E: Engine>` answers base's `TextReader`,
   `Windows` is the engine. The `Engine` trait is there for tests' stand-ins (the 6-thread check runs on one).
2. The windows crate needs these features for it: Foundation, Foundation_Collections, Globalization,
   Graphics_Imaging, Media_Ocr, Storage_Streams (asked at R17's merge).
3. The app makes one reader and shares it (an Arc). Its lock is what keeps one read at a time; a second reader would
   make a second engine, which reads at the same time.
4. The engine is made at the first read and kept. While Windows has none, each read asks again, and says
   `UNAVAILABLE`: `ReadError::Unavailable` with 1.7.17's words. Any other error of Windows is
   `ReadError::Failed("[WinError <code>] <words>")` (`python_words`), as Python printed it.
5. Never read on the window's thread: a read waits for Windows (0.5 to 40 ms here, more for a large part). The
   tracer's reads run on its worker threads, as in 1.7.17. Nothing needs setting up on those threads.
6. Pad under 40 px, convert to BGRA, leave the side limit to Windows: `padded_bgra` does the first two, and
   read_region keeps its parts at 9,000 px.
7. The live checks (plan 6.2: two that skip without a reader) say why they skip, as `tests\common\mod.rs` does. They
   compare texts, as boxes may differ on another Windows: the sample's label read gives "90" to "40" and "20" to
   "20k"; six reads at once through the lock all give their words. The "no reader" words can be tried live with the
   language "qaa" (`Windows::for_language`), and every other rule with a stand-in engine.

R20 (the tracer's labels, `rust\tracer\src\labels.rs`):
1. read_region is `src\region.rs`'s `read_region`: the part cut in whole pixels, k (OCR_SIDE / side over 9,000 px,
   else max(1, min(scale, 4000 / side))), SciPy's zoom of order 1 as `zoom` does it, then the words put back with
   x0 + x / kx. Take `zoom` as it is: it gives 1.7.17's pictures byte for byte, the black last row or column too.
2. Record the reader's words for R20's fixtures by part and treatment, as `reads.json` keeps them (the part, the
   scale, the picture's size, CRC-32 and Adler-32, the words). A test then stands in the recorded words for the
   reader and checks the picture's mark as well, so a zoom that changed shows.
3. Read errors reach the tracer's note as 1.7.17 wrote it. The label read says "Couldn't read axis labels:
   <the words without their end period>. Enter the values manually." for both kinds of error. The automatic read
   (R22) gives `Unavailable`'s words as a sentence of their own, and " Windows OCR returned an error" for `Failed`.
4. R22 can check its read_strip (cubic zoom, gray, sharp, copies) against the marks of the 63 automatic read's and
   26 treated parts here (`reads.json`'s auto_read.strips and treatments, each with its picture's mark).
5. A recorder that draws with Qt's offscreen platform sets QT_QPA_FONTDIR to Windows' fonts, or the sample has no
   labels.

## Files

- `src\lib.rs` the reader's rules; `src\winrt.rs` Windows' reader; `src\region.rs` read_region and SciPy's zoom.
- `tests\against_python.rs`, `tests\reader.rs`, `tests\common\mod.rs`; `examples\measure.rs`.
- `record_reads.py` the recorder; `python\` the record: `reads.json`, `sample.png`, `auto-*.png` (63),
  `treated-*.png` (26).
- Its own Cargo project (`[workspace]` empty), with base by path for the `TextReader` trait and Python's strip;
  `target\` is git-ignored.
