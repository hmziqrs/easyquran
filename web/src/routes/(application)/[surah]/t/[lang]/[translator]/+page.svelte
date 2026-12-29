<script lang="ts">
  import SurahPageRoute from "#src/routes/(application)/_reader/SurahPageRoute.svelte";

  let { data } = $props();
</script>

{#key `${data.pageData.surah.num}:${data.pageData.normalization.sourceId}`}
  <SurahPageRoute {data} />
{/key}
