// The contract between the page and Rust, by name (plan section 2): every command with its argument and its answer,
// every event with what it carries. They start empty; each part's generated file (<part>.gen.ts, written by
// `cargo test -p studio`) adds its own:
//
//   declare module "./maps" {
//     interface Commands { eq_open: { args: EqOpenArgs; answer: EqOpenAnswer } }
//     interface Events { "run-progress": RunProgress }
//   }
//
// so call() and on() know each name's argument, answer and payload, and svelte-check finds a page that uses one
// wrongly. A command takes one struct, sent as `args` (plan 2.2); a command with no input takes an empty one.

/** Every command: `{ args: <its struct>; answer: <what it answers> }`. */
export interface Commands {}

/** Every event from Rust (or from another window): what it carries. */
export interface Events {}

export type CommandName = keyof Commands & string;
export type EventName = keyof Events & string;

export type Args<K extends CommandName> = Commands[K] extends { args: infer A } ? A : never;
export type Answer<K extends CommandName> = Commands[K] extends { answer: infer R } ? R : never;
export type Payload<E extends EventName> = Events[E];

/** An argument a command can do without: none at all, or an empty struct. */
type NoInput = null | undefined | void | Record<string, never>;

/** call()'s arguments after the name: none for a command with no input, else its struct. */
export type ArgsOf<K extends CommandName> = [Args<K>] extends [NoInput] ? [args?: Args<K>] : [args: Args<K>];
