/** The rows of a demo's window (Rows.svelte), to change while it shows. */
export function counted(count: number) {
  const props = $state({ count });
  return props;
}
