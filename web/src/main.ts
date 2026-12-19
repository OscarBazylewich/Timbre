import "./theme/tokens.css";
import "./theme/base.css";
import "./theme/controls.css";
import "./theme/focus.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { windowLabel } from "./window-label";

export default mount(App, { target: document.body, props: { label: windowLabel() } });
