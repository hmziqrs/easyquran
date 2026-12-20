<script lang="ts">
  import { untrack } from "svelte";
  import TranslationModal from "../TranslationModal.svelte";

  let {
    expose,
  }: {
    expose: (setter: (open: boolean) => void) => void;
  } = $props();

  let open = $state(true);
  untrack(() =>
    expose((next: boolean) => {
      open = next;
    }),
  );
</script>

<TranslationModal bind:open />
