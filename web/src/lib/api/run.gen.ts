// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Analysis } from "./types/Analysis.gen";
import type { AutoArgs } from "./types/AutoArgs.gen";
import type { AutoResult } from "./types/AutoResult.gen";
import type { EqText } from "./types/EqText.gen";
import type { FormArgs } from "./types/FormArgs.gen";
import type { LeftAnswer } from "./types/LeftAnswer.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { ProfileArgs } from "./types/ProfileArgs.gen";
import type { ProfileEq } from "./types/ProfileEq.gen";
import type { ReadArgs } from "./types/ReadArgs.gen";
import type { RunArgs } from "./types/RunArgs.gen";
import type { RunEnded } from "./types/RunEnded.gen";
import type { RunProgress } from "./types/RunProgress.gen";
import type { RunStarted } from "./types/RunStarted.gen";
import type { RunState } from "./types/RunState.gen";
import type { StepAnswer } from "./types/StepAnswer.gen";
import type { Typed } from "./types/Typed.gen";
import type { WithSettings } from "./types/WithSettings.gen";

declare module "./maps" {
  interface Commands {
    eq_analysis: { args: WithSettings; answer: Analysis };
    eq_auto: { args: AutoArgs; answer: AutoResult };
    run_start: { args: RunArgs; answer: RunStarted };
    run_state: { args: NoArgs; answer: RunState };
    run_cancel: { args: NoArgs; answer: null };
    eq_read_filters: { args: ReadArgs; answer: EqText };
    eq_read_profile: { args: ProfileArgs; answer: ProfileEq | null };
    form_typed: { args: FormArgs; answer: Typed };
    form_left: { args: FormArgs; answer: LeftAnswer };
    form_step: { args: FormArgs; answer: StepAnswer };
  }
  interface Events {
    "run-progress": RunProgress;
    "run-ended": RunEnded;
  }
}

export {};
