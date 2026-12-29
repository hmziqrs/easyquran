<script lang="ts">
  import { TooltipProvider } from "@hmziqrs/brand-svelte/ui/tooltip";
  import type { StackedTranslation } from "#lib/data/quran-types.js";
  import VerseTools from "#src/routes/(application)/_reader/VerseTools.svelte";

  let {
    text,
    vKey,
    lanes = [],
  }: { text: string; vKey: string; lanes?: readonly StackedTranslation[] } = $props();
</script>

<TooltipProvider>
  <VerseTools {text} {vKey} {lanes} />
</TooltipProvider>
