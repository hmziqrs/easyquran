<script lang="ts">
  import { goto } from "$app/navigation";
  import { appealTokenFromInput } from "#lib/appeal/route.js";
  import { Page, PageHeader } from "#lib/components/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Label } from "#lib/components/ui/label/index.js";
  import {
    appeal_entry_help,
    appeal_entry_label,
    appeal_entry_submit,
    appeal_intro,
    appeal_invalid_link,
    appeal_page_title,
  } from "#lib/i18n/m/appeal.js";

  let entry = $state("");
  let invalid = $state(false);

  function openAppeal(event: SubmitEvent): void {
    event.preventDefault();
    const token = appealTokenFromInput(entry);
    if (token === null) {
      invalid = true;
      return;
    }
    invalid = false;
    void goto(`/appeal/${token}`);
  }
</script>

<svelte:head>
  <title>{appeal_page_title()}</title>
  <meta name="robots" content="noindex" />
</svelte:head>

<main id="main" tabindex="-1">
  <Page>
    <PageHeader title={appeal_page_title()} lede={appeal_intro()} />
    <form class="flex flex-col gap-3" onsubmit={openAppeal}>
      <Label for="appeal-entry">{appeal_entry_label()}</Label>
      <Input
        id="appeal-entry"
        name="appeal-entry"
        autocomplete="off"
        spellcheck={false}
        class="h-9 rounded-control bg-background px-3 text-sm aria-invalid:border-destructive"
        aria-describedby="appeal-entry-help"
        aria-invalid={invalid ? "true" : undefined}
        bind:value={entry}
      />
      <p id="appeal-entry-help" class="text-xs text-muted-foreground">{appeal_entry_help()}</p>
      {#if invalid}
        <p role="alert" class="text-sm text-destructive">{appeal_invalid_link()}</p>
      {/if}
      <Button
        type="submit"
        class="h-9 min-h-0 self-start rounded-control bg-brand px-4 text-sm font-medium text-on-brand hover:bg-brand/90"
      >{appeal_entry_submit()}</Button>
    </form>
  </Page>
</main>
