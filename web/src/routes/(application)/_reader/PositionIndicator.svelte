<script lang="ts">
  import { reader } from "#lib/stores/reader.svelte.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { positionLabel } from "./position-label";

  let {
    initial,
  }: {
    initial: { globalPage: number; juz?: number | null; hizb?: number | null };
  } = $props();

  const copy = getReaderUiCopy();

  const position = $derived(reader.position ?? initial);
</script>

<span class="hidden min-w-0 truncate text-xs tabular-nums text-muted-foreground sm:inline">{positionLabel(copy, position)}</span>
