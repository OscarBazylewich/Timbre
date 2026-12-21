// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Form } from "./Form.gen";

/**
 * A settings box's text (form_typed, form_left, form_step): its form, its setting's path, its kind, the text in it,
 * the step (1 or -1, form_step), and the values the form holds (its from/to pair's other value).
 */
export type FormArgs = { form?: Form, path?: string, kind?: "num" | "intlist" | "numlist", text?: string, n?: 1 | -1, settings?: Record<string, unknown>, };
