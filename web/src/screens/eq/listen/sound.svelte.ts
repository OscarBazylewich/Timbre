// Listen's sound (EW-L05 to L13, L23, L37 to L39): Play and Stop, the sound chosen, its volume, Same level, the tone
// and your audio file. Rust plays; this page asks it one thing at a time, the newest last, for commands asked at once
// could end in any order. A change while it plays goes at once.

import { open } from "@tauri-apps/plugin-dialog";
import { call, on } from "../../../lib/api";
import { studioError } from "../../../lib/api/errors";
import { fault } from "../../../lib/api/faults";
import type { AudioArgs } from "../../../lib/api/types/AudioArgs.gen";
import type { Levels } from "../../../lib/api/types/Levels.gen";
import type { ListenChoices } from "../../../lib/api/types/ListenChoices.gen";
import { boxes } from "../../main/boxes.svelte";
import { saving } from "../../main/settings/saves";
import { words, type MakeEq } from "../layout/eq.svelte";
import { fileName } from "./pins";

export type Source = NonNullable<AudioArgs["source"]>;
export const SOUNDS: { value: Source; text: string }[] = [
  { value: "music", text: "Music (short loop)" },
  { value: "pink", text: "Pink noise" },
  { value: "white", text: "White noise" },
  { value: "sweep", text: "Sweep 20 Hz-20 kHz" },
  { value: "tone", text: "Tone (select a frequency)" },
  { value: "file", text: "Your audio file" },
];
export const FILE_KINDS = "MP3, FLAC, WAV, OGG…";
const AUDIO = ["mp3", "flac", "wav", "ogg", "opus", "aiff", "aif"];
/** The tone's slider has this many places in its range. */
export const PLACES = 10000;
const TONE = { min: 20, max: 20000 };

const within = (v: unknown, min: number, max: number, usual: number): number =>
  typeof v === "number" && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : usual;

/** "632 Hz", "1.25 kHz". */
export const toneText = (hz: number): string => (hz >= 1000 ? `${(hz / 1000).toFixed(2)} kHz` : `${Math.round(hz)} Hz`);

interface Step {
  does: "play" | "set" | "stop";
  args: AudioArgs;
}

/** What the page keeps of it while its web view is gone. */
export interface KeptSound {
  begun: boolean;
  made: boolean;
  source: Source;
  read: boolean;
  line: string;
}

export class Sound {
  readonly eq: MakeEq;
  /** The versions and the one chosen, as Play begins with them. */
  readonly #versions: () => AudioArgs;

  source = $state<Source>("music");
  volume = $state(-24);
  sameLevel = $state(true);
  /** The tone's place between From and To (0 to 1). */
  place = $state(0.5);
  from = $state(TONE.min);
  to = $state(TONE.max);
  /** The highest tone the sound card plays. */
  #top = $state(TONE.max);
  readonly hz = $derived.by(() => {
    const low = Math.min(Math.max(this.from, TONE.min), this.#top);
    const high = Math.min(Math.max(this.to, low), this.#top);
    return low * (high / low) ** this.place;
  });

  /** The music is made at its first Play: a moment. */
  making = $state(false);
  /** Each version's level, once Listen has played. */
  levels = $state.raw<ReadonlyMap<string, number>>(new Map());
  /** Your audio file's line, and whether one is read. */
  line = $state(FILE_KINDS);
  read = $state(false);

  /** What Play's button asked for last, until Rust has done it. */
  #asked = $state<boolean | null>(null);
  #sounding = $state(false);
  readonly playing = $derived(this.#asked ?? this.#sounding);
  #sweep = $state<number | null>(null);
  /** The frequency on Make an EQ's graph: the tone's or the sweep's, while it plays. */
  readonly marker = $derived.by(() => {
    if (!this.#sounding || this.#asked === false) return null;
    return this.source === "tone" ? this.hz : this.source === "sweep" ? this.#sweep : null;
  });

  /** Rust has the sound's settings from here on: before its first Play, Play gives them all. */
  #begun = false;
  #made = false;
  #steps: Step[] = [];
  #busy: Promise<void> | null = null;
  #file = 0;
  /** How often the window has gone to the tray. */
  #hides = 0;

  constructor(eq: MakeEq, versions: () => AudioArgs, choices: Partial<ListenChoices> = {}, before: KeptSound | null = null) {
    this.eq = eq;
    this.#versions = versions;
    this.source = SOUNDS.find((s) => s.value === choices.src && s.value !== "file")?.value ?? "music";
    this.volume = Math.round(within(choices.vol, -60, 0, -24));
    this.sameLevel = choices.lm !== false;
    this.place = within(choices.tone, 0, 1, 0.5);
    this.from = Math.trunc(within(choices.tone_from, TONE.min, TONE.max, TONE.min));
    this.to = Math.trunc(within(choices.tone_to, TONE.min, TONE.max, TONE.max));
    if (!before) return;
    [this.#begun, this.#made, this.read, this.line] = [before.begun, before.made, before.read, before.line];
    if (before.read) this.source = before.source;
  }

  kept(): KeptSound {
    return { begun: this.#begun, made: this.#made, source: this.source, read: this.read, line: this.read ? this.line : FILE_KINDS };
  }

  /** What Rust says of the sound, from now on. Returns what ends it. */
  hear(): () => void {
    const offs = [
      on("audio-state", ({ playing }) => {
        this.#sounding = playing;
        if (!playing) this.#sweep = null;
      }),
      on("audio-marker", ({ hz }) => (this.#sweep = hz)),
      // (Rust stops the sound that plays: this is for one that was still to start)
      on("window-hiding", () => {
        this.#hides++;
        this.stop();
      }),
    ];
    return () => offs.forEach((off) => off());
  }

  // ---------------------------------------------------------------- to Rust, in order

  #all(): AudioArgs {
    const { volume, sameLevel, hz } = this;
    return { ...this.#versions(), volume, same_level: sameLevel, tone_hz: hz };
  }

  /** A change of what is heard. Before the first Play there is nothing to tell. */
  tell(args: AudioArgs): void {
    if (this.#begun || this.#busy) this.#next({ does: "set", args });
  }

  #next(step: Step): void {
    const last = this.#steps.at(-1);
    if (step.does === "set" && last && last.does !== "stop") last.args = { ...last.args, ...step.args };
    else this.#steps = [...(step.does === "set" ? this.#steps : this.#steps.filter((s) => s.does === "set")), step];
    this.#busy ??= this.#run();
  }

  /** When Rust has done everything asked of it. */
  async idle(): Promise<void> {
    while (this.#busy) await this.#busy;
  }

  async #run(): Promise<void> {
    for (let step = this.#steps.shift(); step; step = this.#steps.shift()) {
      await this.#do(step);
      if (!this.#steps.some((s) => s.does !== "set")) this.#asked = null;
    }
    this.#busy = null;
  }

  async #do({ does, args }: Step): Promise<void> {
    try {
      if (does === "stop") {
        await call("audio_stop");
        this.#sounding = false;
      } else if (does === "set") this.#take(await call("audio_set", args), args);
      else {
        this.making = args.source === "music" && !this.#made;
        const levels = await call("audio_play", args);
        this.#made ||= args.source === "music";
        this.#begun = true;
        this.#sounding = true;
        this.#take(levels, args);
      }
    } catch (e) {
      if (does !== "play") {
        fault(does === "stop" ? "Couldn't stop Listen's sound" : "Couldn't change Listen's sound", e);
      } else if (studioError(e, "").kind === "missing" && args.source === "file") {
        this.read = false;
        // (stopped meanwhile, or gone to the tray: no file is asked for)
        if (this.#asked) void this.selectFile(true);
      } else {
        this.#sounding = false;
        boxes.say(words(e), "Listen");
      }
    } finally {
      this.making = false;
    }
  }

  #take({ levels, tone_top }: Levels, sent: AudioArgs): void {
    if (levels.length) this.levels = new Map(levels.map((l) => [l.key, l.db]));
    this.#top = tone_top;
    // (From and To go up to the card's own top, which it tells at the first Play)
    if (sent.tone_hz !== undefined && Math.abs(sent.tone_hz - this.hz) > 1e-6) this.tell({ tone_hz: this.hz });
  }

  // ---------------------------------------------------------------- Play and Stop

  toggle(): void {
    if (this.playing) this.stop();
    else this.play();
  }

  /** The sound chosen, from its start. */
  play(): void {
    if (this.source === "file" && !this.read) {
      void this.selectFile(true);
      return;
    }
    this.#asked = true;
    this.#next({ does: "play", args: { source: this.source, ...this.#all() } });
  }

  stop(): void {
    if (!this.playing) return;
    this.#asked = false;
    this.#next({ does: "stop", args: {} });
  }

  // ---------------------------------------------------------------- the choices

  setSource(source: Source): void {
    this.source = source;
    this.#sweep = null;
    this.save({ src: source });
    if (this.playing) this.play();
  }

  setVolume(db: number): void {
    this.volume = db;
    this.tell({ volume: db });
  }

  setSameLevel(on: boolean): void {
    this.sameLevel = on;
    this.tell({ same_level: on });
    this.save({ lm: on });
  }

  setPlace(place: number): void {
    this.place = place;
    this.tell({ tone_hz: this.hz });
  }

  setRange(range: { from?: number; to?: number }): void {
    this.from = range.from ?? this.from;
    this.to = range.to ?? this.to;
    this.tell({ tone_hz: this.hz });
    this.save({ tone_from: this.from, tone_to: this.to });
  }

  #changed: Partial<ListenChoices> = {};
  #saving = false;
  /** Choices for the next start: each slider's as it is let go. One save at a time, the newest last. */
  save(choices: Partial<ListenChoices>): void {
    this.#changed = { ...this.#changed, ...choices };
    if (!this.#saving) saving(this.#saveNow());
  }

  async #saveNow(): Promise<void> {
    this.#saving = true;
    while (Object.keys(this.#changed).length) {
      const value = this.#changed;
      this.#changed = {};
      await call("app_set_ui", { key: "listen", value }).catch((e: unknown) => this.eq.say(words(e)));
    }
    this.#saving = false;
  }

  // ---------------------------------------------------------------- your audio file

  /** Your own file, chosen in Windows' window and read by Rust. then: Play waits for it. */
  async selectFile(then = false): Promise<void> {
    const hides = this.#hides;
    const path = await open({
      title: "Your audio file",
      defaultPath: this.eq.state.home || undefined,
      filters: [
        { name: "Audio", extensions: AUDIO },
        { name: "All files", extensions: ["*"] },
      ],
    }).catch((e: unknown) => {
      boxes.say(words(e), "Listen");
      return null;
    });
    if (!path) {
      // (nothing to play: not the sound before)
      if (then || !this.read) this.stop();
      return;
    }
    const mine = ++this.#file;
    const name = fileName(path);
    this.line = `${name} (loading…)`;
    try {
      const file = await call("audio_open_file", { path });
      // (null: another file was chosen while this one was read)
      if (!file || mine !== this.#file) return;
      this.line = file.words;
      if (!file.read) {
        if (then) this.stop();
        return;
      }
      this.read = true;
      this.#begun = true;
      const plays = this.playing || (then && hides === this.#hides);
      this.source = "file";
      this.save({ src: "file" });
      if (plays) this.play();
    } catch (e) {
      if (mine !== this.#file) return;
      this.line = FILE_KINDS;
      if (then) this.stop();
      boxes.say(words(e), "Listen");
    }
  }
}
