import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { defaultRecordingId } from "#lib/audio/catalogue.js";

vi.mock("$app/env", () => ({ browser: true }));

const elements: FakeAudio[] = [];

function interrupted(): Error {
  return Object.assign(new Error("interrupted"), { name: "AbortError" });
}

class FakeAudio extends EventTarget {
  paused = true;
  preload = "";
  playbackRate = 1;
  currentTime = 0;
  duration = 5;
  #src = "";
  #pending: PromiseWithResolvers<void> | null = null;

  constructor() {
    super();
    elements.push(this);
  }

  get src(): string {
    return this.#src;
  }

  set src(value: string) {
    this.#rejectPending();
    this.#src = value;
    this.paused = true;
  }

  play(): Promise<void> {
    this.paused = false;
    this.#pending = Promise.withResolvers<void>();
    return this.#pending.promise;
  }

  pause(): void {
    if (this.paused) return;
    this.paused = true;
    this.#rejectPending();
    queueMicrotask(() => this.dispatchEvent(new Event("pause")));
  }

  arrive(): void {
    if (this.paused) return;
    this.#pending?.resolve();
    this.#pending = null;
    this.dispatchEvent(new Event("playing"));
  }

  end(): void {
    this.paused = true;
    this.dispatchEvent(new Event("pause"));
    this.dispatchEvent(new Event("ended"));
  }

  #rejectPending(): void {
    this.#pending?.reject(interrupted());
    this.#pending = null;
  }
}

async function engine() {
  const { audio } = await import("#lib/audio/engine.svelte.js");
  return audio;
}

function element(): FakeAudio {
  const last = elements.at(-1);
  if (!last) throw new Error("no audio element");
  return last;
}

async function pass(ms = 0): Promise<void> {
  await vi.advanceTimersByTimeAsync(ms);
}

const RECORDING = defaultRecordingId() ?? "";
const SURAH = [{ surah: 1, from: 1, to: 7 }];
const REPEAT = { surah: 2, from: 255, to: 255, ayahRepeat: 3, setRepeat: 1, delayMs: 1500 };

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers();
  vi.stubGlobal("Audio", FakeAudio);
  localStorage.clear();
  elements.length = 0;
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("a user pause", () => {
  it("wins while the ayah is loading and never counts as a failed load", async () => {
    const audio = await engine();
    audio.playQueue(RECORDING, SURAH);
    await pass();

    for (let i = 0; i < 4; i++) {
      audio.pause();
      await pass(10_000);
      expect(audio.status).toBe("paused");
      expect(element().paused).toBe(true);
      audio.play();
      await pass();
    }
    element().arrive();

    expect(audio.status).toBe("playing");
    expect(audio.attempt).toBe(0);
    expect(audio.item).toEqual({ surah: 1, ayah: 1 });
  });

  it("wins during a retry wait", async () => {
    const audio = await engine();
    audio.playQueue(RECORDING, SURAH);
    await pass();
    element().dispatchEvent(new Event("error"));
    await pass();
    audio.pause();
    await pass(10_000);

    expect(audio.status).toBe("paused");
    expect(element().paused).toBe(true);

    audio.play();
    await pass();

    expect(element().paused).toBe(false);
  });

  it("wins in the repeat gap, and play resumes the same repeat", async () => {
    const audio = await engine();
    audio.startRepeat(RECORDING, REPEAT, 286);
    await pass();
    element().arrive();
    element().end();
    await pass();
    audio.pause();
    await pass(10_000);

    expect(audio.status).toBe("paused");
    expect(element().paused).toBe(true);

    audio.toggle();
    await pass();

    expect(element().paused).toBe(false);
    expect(element().src).toContain("002255");
    expect(audio.repeatStep?.ayahPass).toBe(2);
  });

  it("does not restart the queue when play is pressed in the repeat gap", async () => {
    const audio = await engine();
    audio.playQueue(RECORDING, SURAH);
    audio.startRepeat(RECORDING, REPEAT, 286);
    await pass();
    element().arrive();
    element().end();
    await pass();
    audio.play();
    await pass(1500);

    expect(element().src).toContain("002255");
    expect(audio.repeatStep?.ayahPass).toBe(2);
  });

  it("keeps a blocked autoplay paused until the next play", async () => {
    const audio = await engine();
    class BlockedAudio extends FakeAudio {
      override play(): Promise<void> {
        return Promise.reject(Object.assign(new Error("blocked"), { name: "NotAllowedError" }));
      }
    }
    vi.stubGlobal("Audio", BlockedAudio);
    audio.playQueue(RECORDING, SURAH);
    await pass(10_000);

    expect(audio.status).toBe("paused");
    expect(audio.attempt).toBe(0);
  });
});
