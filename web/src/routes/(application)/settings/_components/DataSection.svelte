<script lang="ts">
  import { SectionHead } from "@hmziqrs/brand-svelte";
  import { toast } from "svelte-sonner";
  import { cn } from "#lib/utils.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import {
    applyImport,
    downloadExportFile,
    livePorts,
    parseExportBundle,
    type ParseFailure,
  } from "#lib/storage/data-export.js";

  let {
    id,
    heading,
    copy,
  }: {
    id: string;
    heading: string;
    copy: SettingsCopy["data"];
  } = $props();

  let fileInput = $state<HTMLInputElement>();

  const quiet =
    "rounded-pill border border-border bg-surface px-4 py-2 text-sm font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground";

  function failureMessage(reason: ParseFailure): string {
    if (reason === "future-version") return copy.errors.future;
    if (reason === "not-export") return copy.errors.notExport;
    return copy.errors.malformed;
  }

  async function onPick(): Promise<void> {
    const input = fileInput;
    const file = input?.files?.[0];
    if (input) input.value = "";
    if (file === undefined) return;
    let raw: unknown;
    try {
      raw = JSON.parse(await file.text());
    } catch {
      toast(copy.errors.malformed);
      return;
    }
    const outcome = parseExportBundle(raw);
    if (!outcome.ok) {
      toast(failureMessage(outcome.reason));
      return;
    }
    const summary = applyImport(outcome.value, livePorts());
    const message = copy.imported(summary.added, summary.skipped);
    toast(summary.invalid > 0 ? `${message} ${copy.invalid(summary.invalid)}` : message);
  }
</script>

<div {id} tabindex="-1" class="flex max-w-[46rem] scroll-mt-24 flex-col gap-6">
  <SectionHead title={heading} lede={copy.intro} size="md" layout="stack" />

  <div class="divide-y divide-border overflow-hidden rounded-card border border-border bg-surface">
    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      <div class="flex min-w-0 flex-col gap-1">
        <h3 class="text-sm font-medium text-foreground">{copy.exportLabel}</h3>
        <p class="text-sm text-muted-foreground">{copy.exportNote}</p>
      </div>
      <button type="button" onclick={() => downloadExportFile()} class={cn(quiet, "shrink-0")}>
        {copy.exportLabel}
      </button>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      <div class="flex min-w-0 flex-col gap-1">
        <h3 class="text-sm font-medium text-foreground">{copy.importLabel}</h3>
        <p class="text-sm text-muted-foreground">{copy.importNote}</p>
      </div>
      <input
        bind:this={fileInput}
        type="file"
        accept="application/json,.json"
        class="sr-only"
        tabindex="-1"
        aria-hidden="true"
        onchange={onPick}
      />
      <button type="button" onclick={() => fileInput?.click()} class={cn(quiet, "shrink-0")}>
        {copy.importLabel}
      </button>
    </div>
  </div>
</div>
