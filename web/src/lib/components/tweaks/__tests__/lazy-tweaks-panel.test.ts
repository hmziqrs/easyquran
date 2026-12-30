import { afterEach, describe, expect, it, vi } from "vitest";

vi.setConfig({ testTimeout: 15_000 });

vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: "https://eq.test/api",
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

let dispose: (() => void) | null = null;

async function mountFloater(showReaderTools: boolean) {
  vi.resetModules();
  localStorage.setItem("easyquran.prefs", JSON.stringify({ showTweaksFloater: true }));
  const [svelte, prefsModule, appearance, reader, component] = await Promise.all([
    import("svelte"),
    import("#lib/stores/prefs.svelte.js"),
    import("#lib/i18n/appearance-copy.js"),
    import("#lib/i18n/reader-settings-copy.js"),
    import("#lib/components/tweaks/Tweaks.svelte"),
  ]);
  prefsModule.prefs.hydrate();
  const copy = showReaderTools ? reader.getReaderSettingsCopy("en") : appearance.resolveAppearanceCopy("en");
  const target = document.createElement("div");
  document.body.appendChild(target);
  const instance = svelte.mount(component.default, {
    target,
    props: { locale: "en", triggerLabel: "Appearance", loadCopy: () => Promise.resolve(copy), showReaderTools },
  });
  svelte.flushSync();
  dispose = () => {
    void svelte.unmount(instance);
  };
  const trigger = target.querySelector<HTMLButtonElement>('button[aria-controls="tweaks-panel"]');
  if (!trigger) throw new Error("the appearance trigger should render");
  return { copy, trigger };
}

const panel = (): HTMLElement | null => document.querySelector("#tweaks-panel");

afterEach(() => {
  dispose?.();
  dispose = null;
  document.body.innerHTML = "";
  localStorage.clear();
});

describe("appearance panel loaded on first open", () => {
  it("opens with focus on close, then Escape returns focus to the trigger", async () => {
    const { copy, trigger } = await mountFloater(false);
    expect(panel()).toBeNull();
    trigger.click();
    await vi.waitFor(() => expect(document.activeElement?.getAttribute("aria-label")).toBe(copy.closePanel), {
      timeout: 10_000,
    });
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await vi.waitFor(() => expect(panel()).toBeNull());
    expect(document.activeElement).toBe(trigger);
  });

  it("keeps the offline pack and notification controls in the reader", async () => {
    const { copy, trigger } = await mountFloater(true);
    const heading = copy.offlinePack?.heading;
    if (!heading) throw new Error("reader copy should carry the offline pack");
    trigger.click();
    await vi.waitFor(() => expect(panel()?.textContent).toContain(heading), { timeout: 10_000 });
    expect(panel()?.querySelectorAll("hr")).toHaveLength(2);
  });

  it("is never imported statically by the always-mounted trigger", () => {
    const sources = import.meta.glob("#lib/components/tweaks/Tweaks.svelte", {
      query: "?raw",
      import: "default",
      eager: true,
    });
    const trigger = String(Object.values(sources)[0]);
    expect(trigger).toContain('import("./TweaksPanel.svelte")');
    expect(trigger).not.toMatch(/^\s*import\s+(?!type\b)[^(\n]*TweaksPanel/m);
    expect(trigger).not.toMatch(/Notifications|OfflinePack/);
  });
});
