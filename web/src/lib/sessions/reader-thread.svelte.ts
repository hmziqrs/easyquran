import { tick, untrack } from "svelte";

import type { ReadingThread } from "./schema";
import { sessions, type ReaderTarget } from "./store.svelte";

export function trackReaderThread(opts: {
  readonly key: () => string;
  readonly target: () => ReaderTarget | null;
  readonly onResume: (thread: ReadingThread) => void;
  readonly onEnter?: (thread: ReadingThread) => void;
}): void {
  $effect(() => {
    opts.key();
    untrack(() => {
      const target = opts.target();
      if (target === null) return;
      const result = sessions.enter(target);
      opts.onEnter?.(result.thread);
      if (result.resumed) opts.onResume(result.thread);
    });
  });
  $effect(() => {
    const thread = sessions.lateResume;
    if (thread === null) return;
    untrack(() => {
      sessions.clearLateResume();
      opts.onResume(thread);
    });
  });
}

export async function revealVerseMarker(surah: number, ayah: number): Promise<boolean> {
  await tick();
  const marker = document.querySelector<HTMLElement>(`[data-verse-anchor="${surah}:${ayah}"]`);
  if (marker === null) return false;
  marker.scrollIntoView({ behavior: "auto", block: "center" });
  return true;
}
