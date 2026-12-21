// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { CurvesAnswer } from "./types/CurvesAnswer.gen";
import type { CurvesArgs } from "./types/CurvesArgs.gen";
import type { Edited } from "./types/Edited.gen";
import type { EqOpened } from "./types/EqOpened.gen";
import type { EqState } from "./types/EqState.gen";
import type { InputsAnswer } from "./types/InputsAnswer.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { Numbers } from "./types/Numbers.gen";
import type { NumbersArgs } from "./types/NumbersArgs.gen";
import type { PageFilter } from "./types/PageFilter.gen";
import type { PreviewAnswer } from "./types/PreviewAnswer.gen";
import type { SourceArgs } from "./types/SourceArgs.gen";
import type { WithSettings } from "./types/WithSettings.gen";

declare module "./maps" {
  interface Commands {
    eq_open: { args: NoArgs; answer: EqOpened };
    eq_state: { args: NoArgs; answer: EqState };
    eq_save_settings: { args: WithSettings; answer: InputsAnswer };
    eq_curves: { args: CurvesArgs; answer: CurvesAnswer };
    eq_preview: { args: SourceArgs; answer: PreviewAnswer };
    eq_numbers: { args: NumbersArgs; answer: Numbers };
    eq_edit: { args: NumbersArgs; answer: Edited };
    eq_example_filters: { args: WithSettings; answer: Array<PageFilter> };
  }
}

export {};
