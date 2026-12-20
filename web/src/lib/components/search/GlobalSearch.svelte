<script lang="ts">
  import type { Component } from "svelte";
  import { page } from "$app/state";
  import { commandPalette } from "#lib/stores/command-palette.svelte.js";
  import { loadPalette } from "./palette-loader";
  import type { HotkeyHandle } from "#lib/hotkeys.svelte.js";

  let Palette = $state<Component | null>(null);
  let slashHandle: HotkeyHandle | undefined;

  async function ensureLoaded(): Promise<void> {
    if (Palette) return;
    Palette = await loadPalette();
  }

  function open(): void {
    void ensureLoaded();
    commandPalette.show();
  }

  async function resumeLastRead(): Promise<void> {
    const [{ resumeToLastRead }, { routeContextFromParams }] = await Promise.all([
      import("#lib/reader/resume.js"),
      import("#lib/data/quran.js"),
    ]);
    await resumeToLastRead(routeContextFromParams(page.params));
  }

  $effect(() => {
    let destroyed = false;
    let cleanup: (() => void) | undefined;

    void import("#lib/hotkeys.svelte.js").then(({ registerHotkey }) => {
      if (destroyed) return;
      const modK = registerHotkey("Mod+K", () => {
        if (commandPalette.open) commandPalette.hide();
        else open();
      }, { meta: { name: "Toggle command palette" } });

      const slash = registerHotkey("/", (event) => {
        // why: TanStack Hotkeys does not guard IME composition events.
        if (event.isComposing) return;
        open();
      }, { meta: { name: "Open command palette" } });
      slashHandle = slash;

      const resume = registerHotkey("`", (event) => {
        if (event.isComposing) return;
        void resumeLastRead();
      }, { meta: { name: "Continue reading" } });

      cleanup = () => {
        modK.unregister();
        slash.unregister();
        resume.unregister();
      };
    });

    return () => {
      destroyed = true;
      cleanup?.();
      slashHandle = undefined;
    };
  });

  $effect(() => {
    const paletteOpen = commandPalette.open;
    slashHandle?.setOptions({ enabled: !paletteOpen });
  });

  $effect(() => {
    if (commandPalette.open) void ensureLoaded();
  });
</script>

{#if Palette}
  <Palette />
{/if}
