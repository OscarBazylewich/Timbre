// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { TraceAddArgs } from "./types/TraceAddArgs.gen";
import type { TraceAnswer } from "./types/TraceAnswer.gen";
import type { TraceArgs } from "./types/TraceArgs.gen";
import type { TraceCurveArgs } from "./types/TraceCurveArgs.gen";
import type { TraceEditArgs } from "./types/TraceEditArgs.gen";
import type { TraceLineArgs } from "./types/TraceLineArgs.gen";
import type { TraceLoadArgs } from "./types/TraceLoadArgs.gen";
import type { TracePicture } from "./types/TracePicture.gen";
import type { TracePictureArgs } from "./types/TracePictureArgs.gen";
import type { TraceRemoveArgs } from "./types/TraceRemoveArgs.gen";
import type { TraceSaveTxtArgs } from "./types/TraceSaveTxtArgs.gen";
import type { TraceSetArgs } from "./types/TraceSetArgs.gen";
import type { TraceStateArgs } from "./types/TraceStateArgs.gen";
import type { TraceToolArgs } from "./types/TraceToolArgs.gen";

declare module "./maps" {
  interface Commands {
    trace_load: { args: TraceLoadArgs; answer: TraceAnswer };
    trace_picture: { args: TracePictureArgs; answer: TracePicture };
    trace_state: { args: TraceStateArgs; answer: TraceAnswer };
    trace_set: { args: TraceSetArgs; answer: TraceAnswer };
    trace_line: { args: TraceLineArgs; answer: TraceAnswer };
    trace_tool: { args: TraceToolArgs; answer: TraceAnswer };
    trace_auto: { args: TraceArgs; answer: TraceAnswer };
    trace_curve: { args: TraceCurveArgs; answer: TraceAnswer };
    trace_edit: { args: TraceEditArgs; answer: TraceAnswer };
    trace_detect: { args: TraceArgs; answer: TraceAnswer };
    trace_read_labels: { args: TraceArgs; answer: TraceAnswer };
    trace_auto_read: { args: TraceArgs; answer: TraceAnswer };
    trace_add: { args: TraceAddArgs; answer: TraceAnswer };
    trace_save_txt: { args: TraceSaveTxtArgs; answer: TraceAnswer };
    trace_remove_image: { args: TraceRemoveArgs; answer: TraceAnswer };
    trace_sample: { args: TraceArgs; answer: TraceAnswer };
    trace_keep: { args: TraceArgs; answer: TraceAnswer };
    trace_put_back: { args: TraceArgs; answer: TraceAnswer };
  }
}

export {};
