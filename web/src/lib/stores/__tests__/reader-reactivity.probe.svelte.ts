import type { ReaderApi } from "#lib/stores/reader.svelte.js";

export interface VersesObserver {
  runs(): number;
  latest(): string[];
  dispose(): void;
}

export function observeVersesFor(reader: ReaderApi, num: number): VersesObserver {
  let runs = 0;
  let latest: string[] = [];
  const dispose = $effect.root(() => {
    $effect(() => {
      latest = reader.versesFor(num);
      runs++;
    });
  });
  return { runs: () => runs, latest: () => latest, dispose };
}
