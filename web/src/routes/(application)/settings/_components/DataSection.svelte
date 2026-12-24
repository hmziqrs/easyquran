<script lang="ts">
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import { toast } from "svelte-sonner";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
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
    const parts = [copy.imported(summary.added, summary.skipped)];
    if (summary.notKept > 0) parts.push(copy.notKept(summary.notKept));
    if (summary.invalid > 0) parts.push(copy.invalid(summary.invalid));
    toast(parts.join(" "));
  }
</script>

<div {id} tabindex="-1" class="scroll-mt-24 outline-none">
  <SettingsSection title={heading} description={copy.intro}>
    <SettingRow label={copy.exportLabel} description={copy.exportNote} orientation="horizontal">
      <Button variant="outline" size="sm" onclick={() => downloadExportFile()}>
        {copy.exportLabel}
      </Button>
    </SettingRow>

    <SettingRow label={copy.importLabel} description={copy.importNote} orientation="horizontal">
      <input
        bind:this={fileInput}
        type="file"
        accept="application/json,.json"
        class="sr-only"
        tabindex="-1"
        aria-hidden="true"
        onchange={onPick}
      />
      <Button variant="outline" size="sm" onclick={() => fileInput?.click()}>
        {copy.importLabel}
      </Button>
    </SettingRow>
  </SettingsSection>
</div>
