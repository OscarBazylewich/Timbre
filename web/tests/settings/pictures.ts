// Settings for its pictures (tests\settings\pictures.mjs), in the main window with Rust stood in for: ?state=<below>.
// A test page: never in the app's own build.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { cmdError, standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { offerMove } from "../../src/screens/main/settings/folder";
import { BANNERS } from "../main/fixture";
import { DOCUMENTS, FILES, REFUSED, Rust, SETUP, SETUP_FULL, apoState, settings } from "./fixture";

const state = new URLSearchParams(location.search).get("state") ?? "";
const is = (...names: string[]) => names.includes(state);
const LONG =
  "C:\\Users\\you\\OneDrive - A company with a very long name\\Documents\\Music and headphones\\Equalizers\\AutoEQ Studio files, moved 2026-12-21";
const NEW = "D:\\Music\\AutoEQ Studio";
const ZIP = `${DOCUMENTS}\\AutoEQ Studio backup 2026-12-21.zip`;

const rust = new Rust();
if (is("not", "setup", "setup-full", "setup-error")) rust.put({ apo: apoState("not"), banner: BANNERS.setup });
if (is("none")) rust.put({ apo: apoState("none"), banner: BANNERS.download, features: { ...rust.state.features, mode: "simple", shown: [] } });
if (is("notes")) {
  rust.put({
    hotkey_note: REFUSED("Ctrl+Alt+E"),
    onoff_hotkey: "",
    onoff_note: REFUSED("Ctrl+Alt+Space"),
    files_folder: LONG,
    files_custom: true,
  });
}
if (is("features-custom")) {
  const on = ["adjust", "manual", "history", "all_results"];
  rust.put({ features: { mode: "custom", on, defaults: false, shown: on } });
}
if (is("features-simple")) rust.put({ features: { mode: "simple", on: [], defaults: true, shown: [] } });
rust.setup = is("setup") ? SETUP : SETUP_FULL;

standIn(
  {
    ...rust.handlers,
    help_hover: null,
    apo_add: () => {
      throw cmdError("words", "Couldn't update config.txt: [WinError 5] Access is denied");
    },
    files_folder_check: is("folder-refused") ? "That folder is inside your Targets folder. Choose the folder containing Targets, or a different folder." : null,
    files_folder_count: { same: false, count: is("folder-use") ? 0 : 214 },
    files_folder_change: {
      moved: { moved: 214, renamed: 2, highest: 3 },
      folder: NEW,
      restart: true,
    },
    files_old_places: {
      offer: true,
      folder: FILES,
      places: ["C:\\AutoEQ Studio\\inputs\\target", "C:\\AutoEQ Studio\\inputs\\measurement", "C:\\AutoEQ Studio\\output"],
      count: 37,
    },
    backup_read: {
      question:
        "Restore backup from 2026-12-20 18:04 (214 files, 6 profiles)?\n\nThis replaces your current settings, History, " +
        "profiles, and matching files (other files are kept). Your current data is backed up first, then the app restarts.",
      made: "2026-12-20 18:04",
      files: 214,
      profiles: 6,
    },
    backup_restore: () =>
      is("restore-busy")
        ? new Promise(() => {})
        : {
            words: `Restored 214 files. Your previous data was backed up to ${DOCUMENTS}\\AutoEQ Studio before restore 2026-12-21.zip.\n\nAutoEQ Studio will now restart.`,
            files: 214,
            profiles: 6,
            kept: "",
            skipped: [],
            no_apo: [],
          },
    app_restart: null,
  },
  {
    plugin: (cmd) => {
      const twice = (globalThis as { asked?: boolean }).asked;
      (globalThis as { asked?: boolean }).asked = true;
      // (a refused folder: the picker that comes again stays open, as Windows' own would)
      if (cmd === "plugin:dialog|open") return is("restore", "restore-done", "restore-busy") ? ZIP : twice ? new Promise(() => {}) : NEW;
      throw new Error(cmd);
    },
  },
);
bubbleLayer();

const w = await settings(document.body);
const drawn = async (find: () => Element | null | undefined) => {
  while (!find()) await new Promise((r) => requestAnimationFrame(r));
};
await drawn(() => w.ctl("hotkey"));
const press = async (name: string) => {
  await drawn(() => {
    const b = w.ctl(name);
    return b && !b.disabled ? b : null;
  });
  w.ctl(name).click();
};
if (is("setup", "setup-full", "setup-error")) await press("apo-add");
if (is("setup-error")) await press("setup-add");
if (is("features", "features-custom", "features-simple")) await press("features-select");
if (is("remove")) await press("apo-remove");
if (is("folder", "folder-use", "folder-refused", "folder-moved")) await press("files-change");
if (is("folder-moved")) await press("talk-move");
if (is("offer")) void offerMove(DOCUMENTS);
if (is("restore", "restore-done", "restore-busy")) await press("backup-load");
if (is("restore-done", "restore-busy")) await press("talk-yes");
if (is("restore-done")) {
  await drawn(() => (document.querySelector("dialog")?.textContent?.includes("Restored") ? document.body : null));
}
if (!is("", "not", "none", "notes", "end")) await drawn(() => document.querySelector("dialog[open]"));
if (is("setup-error")) await drawn(() => (document.querySelectorAll("dialog[open]").length > 1 ? document.body : null));
if (is("folder-moved")) await drawn(() => (document.querySelector("dialog")?.textContent?.includes("Moved") ? document.body : null));
if (is("end")) w.c.querySelector(".slot:not([hidden]) .screen")!.scrollTop = 1e5;
document.documentElement.dataset.ready = "";
