// The layout tests' own commands (vite.config.ts), as the tests call them.

import "vitest/browser";

declare module "vitest/browser" {
  interface BrowserCommands {
    colorScheme: (scheme: "light" | "dark") => Promise<void>;
    forcedColors: (on: boolean) => Promise<void>;
    reducedMotion: (on: boolean) => Promise<void>;
    holdPointer: (selector: string) => Promise<void>;
    releasePointer: () => Promise<void>;
    pointerAway: () => Promise<void>;
    picture: (selector: string) => Promise<string>;
    variable: (name: string) => Promise<string | null>;
  }
}
