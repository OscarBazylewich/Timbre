//! AutoEQ Studio's tracer, "Trace a graph image" (ui\trace_core.py, and the picture part of ui\trace_window.py).
//!
//! - `picture`: a picture file read as 1.7.17 reads it with Qt: the six kinds, Qt's size limit, transparent parts on
//!   white, the 16 MP scale, the same-picture mark, the picture's name and its JPEG mark.
//! - `core_axes`: the Tracer's state, the background and colour distances, the grid lines, the plot's frame, the
//!   frequencies of the grid lines, the calibration (pixels to Hz and dB) and the red and blue lines.
//! - `labels`: the axis labels read with a text reader, matched to the grid lines, and put into the values.
//! - `values`: the values of the boxes, the app's own values for each picture ("default") and the user's ("custom").
//! - `trace`: Click curve and Trace automatically, with their retries and messages.
//! - `curves`: the curve rows and tools: add, select, rename, remove, Undo and Redo, Smooth, Draw, Erase, Clear.
//! - `save`: the points and the file text, the files to save, a target added back, and 3 Save's words.
//! - `auto`: the automatic read of a graph's picture: its grid and labels (numbers drawn with fontdue where the
//!   reader can't read them), the measurement's curve, the target line, their checks, and the words after a read.

pub mod auto;
pub mod core_axes;
pub mod curves;
pub mod labels;
pub mod picture;
pub mod save;
pub mod trace;
pub mod values;

pub use core_axes::{
    Arrow, Cache, Cal, CalLine, Calib, Curve, Frame, GridLine, Line, Marks, Piecewise, Snapshot, Tracer,
};
pub use labels::{LabelJob, LabelsRead, Pair, Part, Reader};
pub use picture::{CANT_READ, Mark, Picture, Refusal, Rgb};
pub use values::{Adjusted, Auto, Setting, Typed, ValueBox, Values};
