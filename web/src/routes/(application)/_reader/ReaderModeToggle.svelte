<script lang="ts">
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { Icon, type IconName } from "#lib/components/icon/index.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { withModeParam } from "#lib/reader/mode-param.js";
  import { visibleUrl } from "#lib/reader/visible-url.js";
  import { reader, type ReaderMode } from "#lib/stores/reader.svelte.js";
  import { changeTypography } from "./typography-change";

  const copy = getReaderUiCopy();

  function setMode(mode: ReaderMode): void {
    if (reader.mode === mode) return;
    changeTypography(() => {
      reader.setMode(mode);
      // why: kit 3 shallow writes (?v= anchor) live only in visibleUrl, and its sync effect flips back on stale ?mode=.
      void goto(withModeParam(visibleUrl(page), mode), {
        state: page.state,
        shallow: true,
        replace: true,
      });
    });
  }

  const options: { mode: ReaderMode; icon: IconName; label: string; short: string }[] = [
    { mode: "verse", icon: "rows", label: copy.shell.ayahByAyah, short: copy.shell.ayahs },
    { mode: "reading", icon: "book", label: copy.shell.reading, short: copy.shell.reading },
  ];
</script>

<div
  data-reader-mode-toggle
  class="flex flex-none items-center gap-1 rounded-control border border-border p-1"
  role="group"
  aria-label={copy.shell.readingModeLabel}
>
  {#each options as option (option.mode)}
    <button
      type="button"
      data-mode-option={option.mode}
      aria-pressed={reader.mode === option.mode}
      aria-label={option.label}
      title={option.label}
      onclick={() => setMode(option.mode)}
      class="flex h-8 min-w-8 touch-manipulation items-center justify-center gap-2 rounded-button px-2 text-xs font-medium text-foreground-secondary transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring aria-pressed:bg-foreground aria-pressed:text-background aria-pressed:hover:text-background md:px-3"
    >
      <Icon name={option.icon} size={15} />
      <span class="hidden md:inline">{option.short}</span>
    </button>
  {/each}
</div>
