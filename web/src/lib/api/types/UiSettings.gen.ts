// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { GraphViews } from "./GraphViews.gen";
import type { ListenChoices } from "./ListenChoices.gen";
import type { PickerFilters } from "./PickerFilters.gen";

/**
 * The window's own settings, as the screens read them.
 */
export type UiSettings = { graph: GraphViews, listen: ListenChoices, picker: PickerFilters, 
/**
 * Make an EQ's way: "auto" or "hand".
 */
make_way: string, 
/**
 * "The graph while you edit" shows, and where (x, y, width, height in the page's view), or none.
 */
live_graph: boolean, live_graph_place: [number, number, number, number] | null, 
/**
 * "Running in the system tray" was said (once ever).
 */
told_tray: boolean, };
