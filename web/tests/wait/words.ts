// The wait window's words as Rust gives them (studio's wait.rs, whose own tests hold them to 1.7.17's), for the page's
// tests and pictures.

import type { WaitWindow } from "../../src/lib/api/types/WaitWindow.gen";

const FOLDER = "C:\\Users\\you\\Downloads";

export const WORDS: WaitWindow = {
  entry: {
    id: "s1",
    kind: "measurement",
    name: "Truthear Gate",
    sub: "",
    tag: "Hangout 5128",
    site: "Hangout.Audio IEMs (Crinacle, 5128)",
    site_url: "https://graph.hangout.audio/iem/5128/",
    link: "https://graph.hangout.audio/iem/5128/?share=Gate",
    site_page: false,
    as: "measurement",
  },
  title: "Image from the website",
  heading: "Waiting for a graph screenshot of “Truthear Gate”…",
  name_tip: null,
  intro: "Opened on “Hangout.Audio IEMs (Crinacle, 5128)”. Capture its graph:",
  site_tip: null,
  steps: [
    "Maximize your browser for better accuracy, and close any popups over the graph. If this entry isn't shown, select it from the site's list.",
    "Press Win+Shift+S and drag over the graph\nOr click Screenshot on the site to save it to Downloads",
  ],
  target_note: null,
  watches: "Auto-imports the next image from your clipboard or Downloads (watches only this folder):",
  folder: FOLDER,
  description:
    "Waiting for a graph screenshot of “Truthear Gate”… Opened on “Hangout.Audio IEMs (Crinacle, 5128)”. Capture its graph: 1. Maximize your browser for better accuracy, and close any popups over the graph. If this entry isn't shown, select it from the site's list. 2. Press Win+Shift+S and drag over the graph. Or click Screenshot on the site to save it to Downloads. Auto-imports the next image from your clipboard or Downloads (watches only this folder): " +
    FOLDER,
};

export const NO_IMAGE = "No image on clipboard. Copy a graph image first.";
const eighty = (text: string) => `${text.slice(0, 80).trimEnd()}…`;

/** A target entry, with long names of the entry and of the website, and a folder with no space. */
export const LONG: WaitWindow = {
  ...WORDS,
  heading: `Waiting for a graph screenshot of “${eighty("W".repeat(500))}”…`,
  name_tip: "W".repeat(500),
  intro: `Opened on “${eighty("Some website of graphs ".repeat(150))}”. Capture its graph:`,
  site_tip: "Some website of graphs ".repeat(150),
  target_note: "Site target adjustments (like tilt or bass) are captured in the screenshot",
  folder: `C:\\Users\\${"a-name-with-no-space".repeat(4)}\\OneDrive\\Downloads`,
};
