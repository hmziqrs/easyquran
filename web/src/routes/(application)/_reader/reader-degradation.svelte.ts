import type { ReadTierStatus } from "#lib/quran/fetch.js";

export class ReaderDegradationState {
  loadFailed = $state(false);
  failedPage = $state<number | null>(null);
  workerDegraded = $state(false);
  apiDegraded = $state(false);

  reset(): void {
    this.workerDegraded = false;
    this.apiDegraded = false;
    this.loadFailed = false;
    this.failedPage = null;
  }

  applyTierStatus(status: ReadTierStatus): void {
    this.workerDegraded = Boolean(status.workerFailure);
    this.apiDegraded = Boolean(status.apiFailure);
  }

  markPageFailed(localPage: number): void {
    this.loadFailed = true;
    this.failedPage = localPage;
  }

  clearIfMatches(localPage: number): void {
    if (this.failedPage === localPage) {
      this.failedPage = null;
      this.loadFailed = false;
    }
  }
}
