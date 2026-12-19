// The data-* attributes a component passes to its main element: data-guide (the Guide finds a control by it) and
// data-help (its Help entry), plan 1.5.

export type DataAttributes = { [key: `data-${string}`]: string | number | boolean | null | undefined };
