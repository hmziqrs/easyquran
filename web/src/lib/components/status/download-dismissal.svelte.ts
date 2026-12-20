import { offline } from "#lib/offline/offline-store.svelte.js";
import { quran } from "#lib/stores/quran.svelte.js";

class DownloadDismissal {
  #quranRun = $state<number | null>(null);
  #packRun = $state<number | null>(null);

  get quranHidden(): boolean {
    return this.#quranRun === quran.downloadRun;
  }

  get packHidden(): boolean {
    return this.#packRun === offline.run;
  }

  hide(): void {
    this.#quranRun = quran.downloadRun;
    this.#packRun = offline.run;
  }

  show(): void {
    this.#quranRun = null;
    this.#packRun = null;
  }
}

export const downloadDismissal = new DownloadDismissal();
