// The page's way to Rust (plan section 2): call() a command, on() an event, a command's error as a StudioError, and
// the maps that type them. The imports below bring in every part's commands and events: each <part>.gen.ts, made from
// Rust's tables (rust\studio), adds its own to maps.ts, so svelte-check knows each name's argument, answer and payload.
// The types themselves are in types\<Name>.gen.ts. rust\studio's tests check that every part's file is imported here.

import "./apo.gen";
import "./backup.gen";
import "./compare.gen";
import "./devices.gen";
import "./eq.gen";
import "./files.gen";
import "./find.gen";
import "./help.gen";
import "./history.gen";
import "./listen.gen";
import "./profiles.gen";
import "./result.gen";
import "./run.gen";
import "./settings.gen";
import "./tracer.gen";
import "./wait.gen";
import "./windows.gen";

export { call, connected, wellFormed } from "./call";
export { StudioError, studioError, type ErrorKind } from "./errors";
export { on, tellAll } from "./events";
export type { Answer, Args, ArgsOf, CommandName, Commands, EventName, Events, Payload } from "./maps";
