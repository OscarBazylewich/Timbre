// The page of the kit's pictures (pictures.html, served by Vite while pictures.mjs takes them): the app's theme, the
// focus ring's rules, and what the kit draws; last, nestedDialogs() opens a dialog from a dialog over it.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount } from "svelte";
import { focusRing } from "../../src/lib/api/focus-ring";
import KitPictures from "./KitPictures.svelte";
import NestedDialogs from "./NestedDialogs.svelte";

focusRing();
mount(KitPictures, { target: document.body });
(window as { nestedDialogs?: () => void }).nestedDialogs = () => void mount(NestedDialogs, { target: document.body });
document.documentElement.dataset.ready = "";
