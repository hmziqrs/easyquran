import { tick } from "svelte";

import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";

type TypographyWrapper = (change: () => void) => void;

let wrapper: TypographyWrapper | null = null;

export function registerTypographyWrapper(next: TypographyWrapper): () => void {
  wrapper = next;
  return () => {
    if (wrapper === next) wrapper = null;
  };
}

export function changeTypography(change: () => void): void {
  if (wrapper) wrapper(change);
  else change();
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

function firstVisibleVerse(top: number): HTMLElement | null {
  for (const el of document.querySelectorAll<HTMLElement>("[data-verse-key]")) {
    if (el.getBoundingClientRect().bottom > top) return el;
  }
  return null;
}

export function keepVisibleVerse(headerOffset: () => number): TypographyWrapper {
  return (change) => {
    const top = headerOffset();
    const anchor = window.scrollY > 0 ? firstVisibleVerse(top) : null;
    const key = anchor?.dataset.verseKey ?? null;
    const before = anchor?.getBoundingClientRect().top ?? 0;
    const release = stickyNav.suppressProgrammaticScroll();
    change();
    void tick()
      .then(nextFrame)
      .then(() => {
        if (key === null) return;
        const after = document
          .querySelector<HTMLElement>(`[data-verse-key="${CSS.escape(key)}"]`)
          ?.getBoundingClientRect().top;
        if (after !== undefined) window.scrollBy(0, after - before);
      })
      .finally(release);
  };
}
