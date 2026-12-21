//! "Your audio file…" read whole into memory, as 1.7.17's ui\audio.read_file reads it (libsndfile through
//! soundfile, then SciPy's resample_poly): the front left and right channels (a mono file in both ears), at the sound
//! card's rate.
//!
//! - MP3, FLAC, WAV (PCM, float, A-law, µ-law, IMA and MS ADPCM), Ogg Vorbis, AIFF and CAF: symphonia. Its MP3 and
//!   Vorbis decoders drop the encoder's delay and padding as libsndfile's decoders do (gapless: on by default in
//!   symphonia 0.6), and its ID3v2 reader reads past the tag before an MP3's sound, a cover picture of megabytes too
//!   (without that reader the probe looks for the sound in the first 1 MB only).
//! - A WAV file whose lengths symphonia refuses and libsndfile reads (one past its parent's or the file's end, a LIST
//!   chunk of odd length, a file libsndfile never closed) is read again with them mended: `mended_wav`. So is an RF64
//!   or BW64 file (a WAV file whose sizes past 4 GB are in its ds64 chunk), which symphonia has no reader for.
//! - Opus (.opus, or Opus in a .ogg): symphonia's Ogg reader hands over the packets and the Opus header; libopus, the
//!   decoder libsndfile uses, decodes them at 48 kHz with the header's output gain. The header's pre-skip is dropped
//!   from the start and the last page's padding from the end (symphonia marks it). opus-decoder, the pure-Rust
//!   decoder, was measured too (DECISION.md): `OpusEngine::Rust`.
//! - The rate: rubato's FFT resampler, whose ratio is exact (1.7.17 rounded the ratio to a fraction with a
//!   denominator of at most 1000, which only changes rates that aren't the usual ones).
//!
//! A damaged packet is left out; a file cut short gives what could be read before the cut (1.7.17 refused a cut FLAC
//! file and some cut Vorbis files, and played a cut MP3, WAV or Opus file up to the cut).
//!
//! A sound too big for the memory left is a reading failure ("not enough memory"), as Python's MemoryError was in
//! 1.7.17: an allocation that fails ends the program, so the sound and the result at the card's rate are only ever
//! made bigger with try_reserve and try_reserve_exact, whose failure can be told.

use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use opus_decoder::OpusDecoder;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler, WindowFunction};
use symphonia::core::codecs::audio::well_known::*;
use symphonia::core::codecs::audio::{AudioCodecId, AudioCodecParameters, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;

/// A sound's frames: [left, right] each.
pub type Frames = Vec<[f32; 2]>;

/// A file's sound at the file's own rate.
#[derive(Clone, Debug)]
pub struct Sound {
    pub rate: u32,
    pub frames: Frames,
}

/// The FFT resampler's input chunk: about this many frames, each one FFT (no sub-chunks), so the anti-alias filter
/// is long and its cutoff close to the lower rate's top.
const CHUNK: usize = 2048;

/// Opus's own rate: every Opus stream is decoded at it (pre-skip and granule positions count in it too).
const OPUS_RATE: u32 = 48000;

/// The most frames an Opus packet holds at 48 kHz (120 ms).
const OPUS_MAX_FRAMES: usize = 5760;

/// The highest rate a file may have: a damaged header's huge rate would make the resampler's blocks huge.
pub const MAX_RATE: u32 = 768_000;

/// The lowest rate a file may have. Under it a damaged header's tiny rate makes the resampler's blocks and the sound
/// at the card's rate huge (a 244-byte file at 1 Hz asked for gigabytes, and an allocation that fails ends the
/// program); sound files are made at 8,000 Hz and up, a few old ones at 4,000 to 6,000 Hz (from memory).
pub const MIN_RATE: u32 = 1000;

/// The most frames a file's packet may hold. symphonia's decoders make room for the largest packet the header states,
/// in one allocation, before reading any sound: one damaged byte of a CAF file stated 4,278,190,081 frames, and its
/// decoder asked for 8.6 GB, which ended the program. About twice the largest real packet: 131,063 frames, a WAV file
/// of ADPCM in blocks of 64 KB, the most its header can state (FLAC's largest block is 65,535 frames, MP3's 1,152).
pub const MAX_PACKET: u64 = 1 << 18;

/// The reading's words for a sound that doesn't fit in the memory left (Listen shows "Couldn't read …"; these go to
/// the log).
pub const NOT_ENOUGH_MEMORY: &str = "not enough memory";

/// The most frames a byte of a compressed file holds, for the room made before decoding (`room`): MP3's densest
/// frames hold 24 a byte (8 kbit/s at 24 kHz); Opus at 12 kbit/s 32, music in Vorbis or FLAC far fewer.
const COMPRESSED_FRAMES_A_BYTE: u64 = 32;

/// The file's sound at `rate`, as Listen plays it.
pub fn read(path: &Path, rate: u32) -> Result<Frames, String> {
    let sound = decode(path)?;
    to_rate(&sound, rate)
}

/// The file's sound at its own rate.
pub fn decode(path: &Path) -> Result<Sound, String> {
    decode_with(path, OPUS_WAY)
}

/// A file's bytes, already read, decoded (`extension`: the file name's, a hint for the kind).
pub fn decode_bytes(bytes: Vec<u8>, extension: Option<&str>, opus: OpusWay) -> Result<Sound, String> {
    let size = bytes.len() as u64;
    let refused = match open(Box::new(Cursor::new(&bytes[..])), extension) {
        Ok(reader) => return decode_reader(reader, size, opus),
        Err(refused) => refused,
    };
    decode_mended(bytes, extension, opus).unwrap_or(Err(refused))
}

/// symphonia's reader of the file's kind.
fn open<'a>(source: Box<dyn MediaSource + 'a>, extension: Option<&str>) -> Result<Box<dyn FormatReader + 'a>, String> {
    let source = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = extension {
        hint.with_extension(ext);
    }
    symphonia::default::get_probe()
        .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| e.to_string())
}

/// A WAV file that symphonia refused, read again with its lengths mended (`mended_wav`); None when it isn't a WAV file
/// or is refused again (the first refusal's words stand).
fn decode_mended(bytes: Vec<u8>, extension: Option<&str>, opus: OpusWay) -> Option<Result<Sound, String>> {
    let bytes = mended_wav(bytes)?;
    let size = bytes.len() as u64;
    let reader = open(Box::new(Cursor::new(bytes)), extension).ok()?;
    Some(decode_reader(reader, size, opus))
}

/// The bytes of a file that starts as a WAV file (any other file the probe refused isn't read whole).
fn wave_bytes(path: &Path) -> Option<Vec<u8>> {
    let mut head = [0; 12];
    File::open(path).ok()?.read_exact(&mut head).ok()?;
    if is_wave(&head) { std::fs::read(path).ok() } else { None }
}

/// A WAV file's start: RIFF, or RF64 and BW64 (EBU's and the ITU's WAV for files past 4 GB).
fn is_wave(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && [*b"RIFF", *b"RF64", *b"BW64"].contains(&[bytes[0], bytes[1], bytes[2], bytes[3]])
        && bytes[8..12] == *b"WAVE"
}

/// A WAV file's bytes, mended in place where libsndfile reads past what symphonia refuses; None when they aren't a
/// WAV file. libsndfile's rules, as symphonia then reads them:
/// - a data length past the RIFF length or the file's end: read to the file's end. The RIFF length becomes "unknown"
///   (0xFFFFFFFF, as a streaming writer leaves it), so nothing is bound by it;
/// - a LIST chunk of odd length (its last entry's pad byte not counted): skipped by its length, as RIFF says. It is
///   renamed JUNK, a chunk symphonia skips (it reads a LIST of odd length a byte too far);
/// - a RIFF length of 8 over a data length of 0, the lengths libsndfile writes first, so a file it never closed: read
///   to the file's end, the data length "unknown" too. (Other lengths of 0 give no sound, in libsndfile too.)
/// - an RF64 file (BW64 too, which 1.7.17's libsndfile refused: "Format not recognised"): its 32-bit lengths say
///   0xFFFFFFFF and its ds64 chunk holds them in 64 bits. It becomes a RIFF file, its ds64 chunk JUNK, and its data
///   length the one in ds64 when 32 bits hold it (else "unknown": read to the file's end), so a chunk after the sound
///   isn't read as sound.
fn mended_wav(mut bytes: Vec<u8>) -> Option<Vec<u8>> {
    if !is_wave(&bytes) {
        return None;
    }
    let never_closed = bytes[4..8] == 8u32.to_le_bytes();
    let rf64 = bytes[..4] != *b"RIFF";
    bytes[..4].copy_from_slice(b"RIFF");
    bytes[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    // (ds64's data length, when it fits the data chunk's 32 bits)
    let mut data_length = None;
    let mut at = 12usize;
    while let Some(head) = at.checked_add(8).and_then(|end| bytes.get(at..end)) {
        let tag = [head[0], head[1], head[2], head[3]];
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        match &tag {
            // (ds64: the RIFF length, then the data length, each 8 bytes, then the frames and a table)
            b"ds64" if rf64 => {
                data_length = bytes
                    .get(at + 16..at + 24)
                    .and_then(|b| u32::try_from(u64::from_le_bytes(b.try_into().ok()?)).ok())
                    .filter(|&n| n != u32::MAX);
                bytes[at..at + 4].copy_from_slice(b"JUNK");
            }
            b"data" => {
                let mended = match data_length {
                    Some(n) if len == u32::MAX => Some(n),
                    _ if never_closed && len == 0 => Some(u32::MAX),
                    _ => None,
                };
                if let Some(n) = mended {
                    bytes[at + 4..at + 8].copy_from_slice(&n.to_le_bytes());
                }
                break;
            }
            b"LIST" => bytes[at..at + 4].copy_from_slice(b"JUNK"),
            _ => {}
        }
        // (a chunk of odd length is followed by a pad byte)
        at = at.saturating_add(8 + len as usize + (len & 1) as usize);
    }
    Some(bytes)
}

fn decode_reader(mut reader: Box<dyn FormatReader + '_>, size: u64, opus: OpusWay) -> Result<Sound, String> {
    let track = reader.default_track(TrackType::Audio).ok_or("no sound in the file")?;
    let id = track.id;
    let length = track.num_frames;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("no sound in the file")?.clone();
    if params.codec == CODEC_ID_OPUS {
        let head = params.extra_data.as_deref().ok_or("an Opus stream without its header")?;
        return decode_opus(reader.as_mut(), id, head, room(length, size, &params), opus);
    }
    // (symphonia 0.6.1 undoes Vorbis's channel coupling in the wrong order, against the Vorbis I specification's
    // 4.3.5: a file of more than 2 channels comes out with wrong front channels; mono and stereo are right)
    if params.codec == CODEC_ID_VORBIS && params.channels.as_ref().is_some_and(|c| c.count() > 2) {
        return Err("an Ogg Vorbis file of more than 2 channels".to_owned());
    }
    if let Some(n) = params.max_frames_per_packet.filter(|&n| n > MAX_PACKET) {
        return Err(format!("packets of {n} frames"));
    }
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| e.to_string())?;
    let mut rate = params.sample_rate;
    let mut frames = Frames::new();
    // (when the room can't be had, the sound still grows as it is read: the length may be a damaged one that fits)
    let _ = frames.try_reserve_exact(room(length, size, &params));
    let mut planes: Vec<Vec<f32>> = Vec::new();
    while let Some(packet) = next_packet(reader.as_mut(), frames.is_empty())? {
        if packet.track_id != id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => {
                rate = rate.or(Some(buffer.spec().rate()));
                // (planes in symphonia's order: front left, front right, centre, … whatever order the file keeps)
                buffer.copy_to_vecs_planar::<f32>(&mut planes);
                match planes.as_slice() {
                    [] => {}
                    [mono] => {
                        grow(&mut frames, mono.len())?;
                        frames.extend(mono.iter().map(|&v| [clean(v); 2]));
                    }
                    [left, right, ..] => {
                        grow(&mut frames, left.len())?;
                        frames.extend(left.iter().zip(right).map(|(&l, &r)| [clean(l), clean(r)]));
                    }
                }
            }
            Err(Error::DecodeError(_)) | Err(Error::IoError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    frames.shrink_to_fit();
    match rate {
        Some(rate) if (MIN_RATE..=MAX_RATE).contains(&rate) => Ok(Sound { rate, frames }),
        Some(rate) => Err(format!("a rate of {rate} Hz")),
        None => Err("the file doesn't say its rate".to_owned()),
    }
}

/// A float file's sample as the resampler can take it: one that isn't a number is silence, and none is past
/// ±1,000,000 (rubato's FFT stops the program on an infinity or NaN: a damaged float WAV did).
fn clean(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 }
}

/// The frames to make room for before decoding: the length the file states, when the file's `size` can hold that
/// many, else none (the sound then grows as it is read). A damaged length is mostly far past what the file holds: a
/// WAV data length of 0x7FFFFFFF states 536 million frames, 4 GB of room, in a file of any size. PCM's frames take
/// their samples' size in the file, ADPCM's 4 bits a sample; a compressed file holds at most
/// `COMPRESSED_FRAMES_A_BYTE` frames a byte.
fn room(stated: Option<u64>, size: u64, params: &AudioCodecParameters) -> usize {
    let Some(n) = stated else { return 0 };
    let fits = match coded_bits(params.codec) {
        Some(bits) => {
            let channels = params.channels.as_ref().map_or(1, |c| c.count()) as u64;
            n.checked_mul(channels * bits).is_some_and(|b| b / 8 <= size)
        }
        None => n / COMPRESSED_FRAMES_A_BYTE <= size,
    };
    if fits { usize::try_from(n).unwrap_or(0) } else { 0 }
}

/// The bits a sample takes in the file, for the codecs whose stated length comes from the size of their data (PCM
/// and ADPCM); None for a compressed codec.
fn coded_bits(codec: AudioCodecId) -> Option<u64> {
    Some(match codec {
        CODEC_ID_PCM_S8 | CODEC_ID_PCM_U8 | CODEC_ID_PCM_ALAW | CODEC_ID_PCM_MULAW => 8,
        CODEC_ID_PCM_S16LE | CODEC_ID_PCM_S16BE | CODEC_ID_PCM_U16LE | CODEC_ID_PCM_U16BE => 16,
        CODEC_ID_PCM_S24LE | CODEC_ID_PCM_S24BE | CODEC_ID_PCM_U24LE | CODEC_ID_PCM_U24BE => 24,
        CODEC_ID_PCM_S32LE | CODEC_ID_PCM_S32BE | CODEC_ID_PCM_U32LE | CODEC_ID_PCM_U32BE => 32,
        CODEC_ID_PCM_F32LE | CODEC_ID_PCM_F32BE => 32,
        CODEC_ID_PCM_F64LE | CODEC_ID_PCM_F64BE => 64,
        CODEC_ID_ADPCM_MS | CODEC_ID_ADPCM_IMA_WAV | CODEC_ID_ADPCM_IMA_QT => 4,
        _ => return None,
    })
}

/// Room for `more` frames after the ones read, or the reading's failure when the memory left can't hold them.
fn grow(frames: &mut Frames, more: usize) -> Result<(), String> {
    frames.try_reserve(more).map_err(|_| NOT_ENOUGH_MEMORY.to_owned())
}

/// The next packet; None at the end, also at a cut or damaged end once some sound was read (`nothing_yet`: an error
/// before any sound is the file's error).
fn next_packet(
    reader: &mut dyn FormatReader,
    nothing_yet: bool,
) -> Result<Option<symphonia::core::packet::Packet>, String> {
    match reader.next_packet() {
        Ok(p) => Ok(p),
        Err(Error::ResetRequired) => Ok(None),
        Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) if nothing_yet => Err(e.to_string()),
        Err(_) => Ok(None),
    }
}

/// The rate an Opus stream is decoded at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpusRate {
    /// always 48 kHz, Opus's own
    Native,
    /// the header's input rate when Opus can decode at it (8, 12, 16 or 24 kHz), else 48 kHz: libsndfile's choice
    AsWritten,
}

/// The Opus decoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpusEngine {
    /// libopus 1.6.1 through the opus crate 0.4.0 and opusic-sys (a C build, with cmake): libsndfile's decoder
    Libopus,
    /// opus-decoder 0.1.1, pure Rust: measured, not chosen (DECISION.md)
    Rust,
}

/// How an Opus stream is decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpusWay {
    pub rate: OpusRate,
    pub engine: OpusEngine,
}

/// The way this reading decodes Opus.
pub const OPUS_WAY: OpusWay = OpusWay { rate: OpusRate::Native, engine: OpusEngine::Libopus };

/// The file's sound at its own rate, with Opus decoded the way `opus` says.
pub fn decode_with(path: &Path, opus: OpusWay) -> Result<Sound, String> {
    let extension = path.extension().and_then(|e| e.to_str());
    let file = File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    match open(Box::new(file), extension) {
        Ok(reader) => decode_reader(reader, size, opus),
        Err(refused) => wave_bytes(path).and_then(|b| decode_mended(b, extension, opus)).unwrap_or(Err(refused)),
    }
}

/// What the OpusHead says (RFC 7845 5.1): "OpusHead", version, channels, pre-skip (u16), input rate (u32), output
/// gain (i16, Q7.8 dB), mapping family, then for family 1 and up the stream count, the coupled count and the
/// mapping table (family 0: one stream of 1 or 2 channels).
struct OpusHead {
    channels: usize,
    pre_skip: u64,
    input_rate: u32,
    gain_q8: i16,
    family: u8,
    streams: usize,
    coupled: usize,
    mapping: Vec<u8>,
}

impl OpusHead {
    fn read(head: &[u8]) -> Result<OpusHead, String> {
        let damaged = || "an Opus stream with a damaged header".to_owned();
        if head.len() < 19 || &head[..8] != b"OpusHead" {
            return Err(damaged());
        }
        let channels = usize::from(head[9]);
        let family = head[18];
        let (streams, coupled, mapping) = if family == 0 {
            if !(1..=2).contains(&channels) {
                return Err(damaged());
            }
            (1, channels - 1, (0..channels as u8).collect())
        } else {
            let mapping = head.get(21..21 + channels).ok_or_else(damaged)?;
            (usize::from(head[19]), usize::from(head[20]), mapping.to_vec())
        };
        if channels == 0 || streams == 0 || coupled > streams {
            return Err(damaged());
        }
        Ok(OpusHead {
            channels,
            pre_skip: u64::from(u16::from_le_bytes([head[10], head[11]])),
            input_rate: u32::from_le_bytes([head[12], head[13], head[14], head[15]]),
            gain_q8: i16::from_le_bytes([head[16], head[17]]),
            family,
            streams,
            coupled,
            mapping,
        })
    }

    /// Where an output channel comes from (RFC 7845 5.1.1): a slot below twice the coupled streams is a coupled
    /// stream's left or right, a slot after them one mono stream each, 255 silence. (stream, channel in it)
    fn source(&self, channel: usize) -> Result<Option<(usize, usize)>, String> {
        let coupled = self.coupled;
        match usize::from(self.mapping[channel]) {
            255 => Ok(None),
            slot if slot < 2 * coupled => Ok(Some((slot / 2, slot % 2))),
            slot if slot - coupled < self.streams => Ok(Some((slot - coupled, 0))),
            _ => Err("an Opus stream with a damaged header".to_owned()),
        }
    }
}

/// The front left and right channels' places among an Opus stream's channels: Vorbis's order for mapping family 1
/// (RFC 7845 5.1.1.2: 3 channels L C R; 4 FL FR RL RR; 5 to 8 FL FC FR …), else the first two.
fn front_pair(channels: usize, family: u8) -> (usize, usize) {
    match (channels, family) {
        (0 | 1, _) => (0, 0),
        (3 | 5..=8, 1) => (0, 2),
        _ => (0, 1),
    }
}

/// A decoder of an Opus stream's packets that gives the front left and right of each frame.
trait FrontPair {
    /// One packet decoded: its frames, or None for a damaged packet.
    fn decode(&mut self, packet: &[u8]) -> Option<usize>;
    /// Frame `i` of the last packet: [front left, front right], the header's gain applied.
    fn front(&self, i: usize) -> [f32; 2];
}

/// libopus's multistream decoder (it reads family 0's one stream too), the header's gain set in it as libsndfile
/// sets it.
struct Libopus {
    decoder: opus::MSDecoder,
    channels: usize,
    pair: (usize, usize),
    pcm: Vec<f32>,
}

impl Libopus {
    fn new(head: &OpusHead, rate: u32) -> Result<Libopus, String> {
        let bad = |e: opus::Error| e.to_string();
        let mut decoder =
            opus::MSDecoder::new(rate, head.streams as u8, head.coupled as u8, &head.mapping).map_err(bad)?;
        decoder.set_gain(i32::from(head.gain_q8)).map_err(bad)?;
        let pcm = vec![0.0; OPUS_MAX_FRAMES * head.channels];
        Ok(Libopus { decoder, channels: head.channels, pair: front_pair(head.channels, head.family), pcm })
    }
}

impl FrontPair for Libopus {
    fn decode(&mut self, packet: &[u8]) -> Option<usize> {
        self.decoder.decode_float(packet, &mut self.pcm, false).ok()
    }

    fn front(&self, i: usize) -> [f32; 2] {
        [self.pcm[i * self.channels + self.pair.0], self.pcm[i * self.channels + self.pair.1]]
    }
}

/// opus-decoder: one decoder per elementary stream that feeds the front left or right (its own multistream decoder
/// can't split real packets: `split_streams`), the gain applied here.
struct RustOpus {
    decoders: Vec<Option<OpusDecoder>>,
    coupled: usize,
    left: Option<(usize, usize)>,
    right: Option<(usize, usize)>,
    gain: f32,
    pcm: Vec<Vec<f32>>,
}

impl RustOpus {
    fn new(head: &OpusHead, rate: u32) -> Result<RustOpus, String> {
        let (l, r) = front_pair(head.channels, head.family);
        let (left, right) = (head.source(l)?, head.source(r)?);
        let mut decoders: Vec<Option<OpusDecoder>> = (0..head.streams).map(|_| None).collect();
        for (stream, _) in [left, right].into_iter().flatten() {
            if decoders[stream].is_none() {
                let ch = if stream < head.coupled { 2 } else { 1 };
                decoders[stream] = Some(OpusDecoder::new(rate, ch).map_err(|e| e.to_string())?);
            }
        }
        Ok(RustOpus {
            decoders,
            coupled: head.coupled,
            left,
            right,
            gain: 10f32.powf(f32::from(head.gain_q8) / 256.0 / 20.0),
            pcm: vec![vec![0.0; OPUS_MAX_FRAMES * 2]; head.streams],
        })
    }

    fn sample(&self, source: Option<(usize, usize)>, i: usize) -> f32 {
        match source {
            // (the coupled streams come first and decode to 2 channels, left and right in turn)
            Some((stream, ch)) => self.pcm[stream][i * (1 + usize::from(stream < self.coupled)) + ch] * self.gain,
            None => 0.0,
        }
    }
}

impl FrontPair for RustOpus {
    fn decode(&mut self, packet: &[u8]) -> Option<usize> {
        let parts = split_streams(packet, self.decoders.len())?;
        let mut n = None;
        for ((decoder, part), pcm) in self.decoders.iter_mut().zip(parts).zip(&mut self.pcm) {
            if let Some(d) = decoder {
                let got = d.decode_float(&part, pcm, false).ok()?;
                if n.is_some_and(|n| n != got) {
                    return None;
                }
                n = Some(got);
            }
        }
        n
    }

    fn front(&self, i: usize) -> [f32; 2] {
        [self.sample(self.left, i), self.sample(self.right, i)]
    }
}

/// An Opus stream's sound (`room`: the frames at 48 kHz to make room for first, as `room` gives them).
fn decode_opus(
    reader: &mut dyn FormatReader,
    id: u32,
    head: &[u8],
    room: usize,
    opus: OpusWay,
) -> Result<Sound, String> {
    let head = OpusHead::read(head)?;
    let rate = match (opus.rate, head.input_rate) {
        (OpusRate::AsWritten, 8000 | 12000 | 16000 | 24000) => head.input_rate,
        _ => OPUS_RATE,
    };
    let mut decoder: Box<dyn FrontPair> = match opus.engine {
        OpusEngine::Libopus => Box::new(Libopus::new(&head, rate)?),
        OpusEngine::Rust => Box::new(RustOpus::new(&head, rate)?),
    };
    // (the pre-skip and symphonia's trims count at 48 kHz)
    let at_rate = |n48: u64| (n48 * u64::from(rate) / u64::from(OPUS_RATE)) as usize;
    let mut frames = Frames::new();
    let _ = frames.try_reserve_exact(at_rate(room as u64));
    let mut skip = at_rate(head.pre_skip);
    while let Some(packet) = next_packet(reader, frames.is_empty())? {
        if packet.track_id != id {
            continue;
        }
        let Some(n) = decoder.decode(&packet.data) else { continue };
        let start = at_rate(packet.trim_start.get()).min(n);
        let end = n.saturating_sub(at_rate(packet.trim_end.get())).max(start);
        // (symphonia 0.6.1 marks no Opus packet's start as delay, so the pre-skip is dropped here; a start it did
        // mark counts towards it)
        skip = skip.saturating_sub(start);
        let first = (start + skip).min(end);
        skip -= first - start;
        grow(&mut frames, end - first)?;
        frames.extend((first..end).map(|i| decoder.front(i)));
    }
    frames.shrink_to_fit();
    Ok(Sound { rate, frames })
}

/// A multistream packet's parts, one regular Opus packet per stream (RFC 6716 appendix B: every part but the last
/// is in the self-delimiting framing, which has one more length field; it is taken out here). opus-decoder 0.1.1's
/// own multistream decoder reads these parts as a length followed by a packet, which no Opus encoder writes, so it
/// can't decode a multichannel file.
fn split_streams(packet: &[u8], streams: usize) -> Option<Vec<Vec<u8>>> {
    let mut parts = Vec::with_capacity(streams);
    let mut at = 0;
    for _ in 1..streams {
        let (part, used) = self_delimited(packet.get(at..)?)?;
        parts.push(part);
        at += used;
    }
    parts.push(packet.get(at..)?.to_vec());
    Some(parts)
}

/// A frame length (RFC 6716 3.2.1): one byte under 252, else two.
fn length(data: &[u8], at: &mut usize) -> Option<usize> {
    let first = usize::from(*data.get(*at)?);
    *at += 1;
    if first < 252 {
        return Some(first);
    }
    let second = usize::from(*data.get(*at)?);
    *at += 1;
    Some(first + 4 * second)
}

/// The self-delimited Opus packet at the start of `data` (RFC 6716 appendix B), in the regular framing, and the
/// bytes it took.
fn self_delimited(data: &[u8]) -> Option<(Vec<u8>, usize)> {
    let toc = *data.first()?;
    let mut at = 1;
    let mut out = vec![toc];
    let body = match toc & 3 {
        // one frame, or two of the same length: the extra length is the frame's
        0 | 1 => {
            let n = length(data, &mut at)?;
            n * usize::from(toc & 3 == 1) + n
        }
        // two frames: the first's length is kept, the second's (the extra) taken out
        2 => {
            let from = at;
            let first = length(data, &mut at)?;
            out.extend_from_slice(&data[from..at]);
            first + length(data, &mut at)?
        }
        // a frame count byte (VBR flag, padding flag, count), the padding's length, then the lengths
        _ => {
            let count = *data.get(at)?;
            at += 1;
            out.push(count);
            let frames = usize::from(count & 0x3F);
            let mut padding = 0;
            if count & 0x40 != 0 {
                loop {
                    let p = *data.get(at)?;
                    at += 1;
                    out.push(p);
                    padding += if p == 255 { 254 } else { usize::from(p) };
                    if p != 255 {
                        break;
                    }
                }
            }
            let mut sum = 0;
            if count & 0x80 != 0 {
                // (VBR: the lengths of all frames but the last are kept; the last one's is the extra)
                for _ in 1..frames {
                    let from = at;
                    sum += length(data, &mut at)?;
                    out.extend_from_slice(&data[from..at]);
                }
                sum += length(data, &mut at)?;
            } else {
                sum = frames * length(data, &mut at)?;
            }
            sum + padding
        }
    };
    out.extend_from_slice(data.get(at..at + body)?);
    Some((out, at + body))
}

/// The sound at `rate`: as it is at its own rate, else resampled. The length is 1.7.17's: the file's frames times
/// the ratio, rounded up.
pub fn to_rate(sound: &Sound, rate: u32) -> Result<Frames, String> {
    let mut frames = Frames::new();
    if sound.rate == rate || sound.frames.is_empty() {
        frames.try_reserve_exact(sound.frames.len()).map_err(|_| NOT_ENOUGH_MEMORY.to_owned())?;
        frames.extend_from_slice(&sound.frames);
        return Ok(frames);
    }
    if !(MIN_RATE..=MAX_RATE).contains(&sound.rate) || !(MIN_RATE..=MAX_RATE).contains(&rate) {
        return Err(format!("a rate of {} Hz to {rate} Hz", sound.rate));
    }
    let n = sound.frames.len();
    let want = (n as u64 * u64::from(rate)).div_ceil(u64::from(sound.rate)) as usize;
    let (from, to) = (sound.rate as usize, rate as usize);
    // (rubato's FFT works in blocks of from / gcd input frames. An even number of them makes the FFT's output size
    // even, so the delay rubato trims, half that size, is whole: with an odd size the sound came half a frame late)
    let smallest = from / gcd(from, to);
    let chunk = 2 * CHUNK.div_ceil(2 * smallest) * smallest;
    let mut resampler = Fft::<f32>::new_custom(from, to, chunk, 1, 2, WindowFunction::BlackmanHarris2, FixedSync::Both)
        .map_err(|e| e.to_string())?;
    let input = InterleavedSlice::new(sound.frames.as_flattened(), 2, n).map_err(|e| e.to_string())?;
    // (written straight into the frames kept: one copy of the result in memory, not two; room for 1.7.17's length
    // too, so neither resize below moves it)
    let needed = resampler.process_all_needed_output_len(n);
    frames.try_reserve_exact(needed.max(want)).map_err(|_| NOT_ENOUGH_MEMORY.to_owned())?;
    frames.resize(needed, [0.0; 2]);
    let mut output = InterleavedSlice::new_mut(frames.as_flattened_mut(), 2, needed).map_err(|e| e.to_string())?;
    let (_, made) = resampler.process_all_into_buffer(&input, &mut output, n, None).map_err(|e| e.to_string())?;
    frames.truncate(made);
    frames.resize(want, [0.0; 2]);
    Ok(frames)
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}
