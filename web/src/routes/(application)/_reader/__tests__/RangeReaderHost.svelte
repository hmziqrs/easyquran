<script lang="ts">
  import { untrack } from "svelte";
  import RangeReader from "#src/routes/(application)/_reader/RangeReader.svelte";
  import type { RangePageData } from "#lib/data/quran-types.js";

  let {
    initial,
    expose,
  }: {
    initial: RangePageData;
    expose: (setter: (next: RangePageData) => void) => void;
  } = $props();

  let current = $state<RangePageData>(untrack(() => initial));
  untrack(() =>
    expose((next: RangePageData) => {
      current = next;
    }),
  );
</script>

<RangeReader data={current} />
