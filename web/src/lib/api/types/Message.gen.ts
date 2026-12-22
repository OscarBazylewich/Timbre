// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./JsonValue.gen";

/**
 * The messages between windows (plan 2.10's table): the window that acted calls its command first, then tells the
 * main window what to show. The parts' units give the answers their own types.
 */
export type Message = { "type": "FileUsed", answer: JsonValue, say: string, } | { "type": "FileMoved", kind: string, name: string, before: JsonValue, say: string, } | { "type": "UseTarget", answer: JsonValue, } | { "type": "UseDevice", answer: JsonValue, } | { "type": "FilesTicked", answer: JsonValue, } | { "type": "PreviewAdd", key: string, name: string, kind: string, vals: Array<number>, body: JsonValue, } | { "type": "PreviewRemove", key: string, } | { "type": "ShowResult", run: number, id: number, } | { "type": "ShowHistoryEntry", entry: JsonValue, } | { "type": "KeepToCompare", device: string, name: string, note: string, filters: JsonValue, 
/**
 * "graphic": the filters are a graphic EQ's bands
 */
engine: string | null, } | { "type": "ListenChanged", device: string, } | { "type": "HistoryChanged" } | { "type": "SettingsChanged" } | { "type": "InputsChanged" };
