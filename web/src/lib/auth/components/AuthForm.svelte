<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { focusFirstInvalid } from "#lib/auth/components/auth-form-focus.js";
  import { cn } from "#lib/utils.js";
  import { tick, type Snippet } from "svelte";
  import { getAuthCopy } from "#lib/i18n/auth-copy.js";

  const copy = getAuthCopy();

  type Props = {
    heading: string;
    subheading?: string;
    submitLabel: string;
    pending?: boolean;
    serverError?: string | null;
    successNotice?: string | null;
    variant?: "page" | "modal";
    onsubmit: () => void | Promise<void>;
    children?: Snippet;
    footer?: Snippet;
  };

  let {
    heading,
    subheading,
    submitLabel,
    pending = false,
    serverError = null,
    successNotice = null,
    variant = "page",
    onsubmit,
    children,
    footer,
  }: Props = $props();

  let headingClass = $derived(
    variant === "modal"
      ? "text-h3 font-medium"
      : "text-h2 font-medium",
  );
  let subheadingClass = "text-sm text-muted-foreground";

  let formEl: HTMLFormElement | null = $state(null);

  async function handleSubmit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (pending) return;
    await onsubmit();
    await tick();
    if (!formEl) return;
    focusFirstInvalid(formEl);
  }
</script>

<form bind:this={formEl} onsubmit={handleSubmit} class="flex flex-col gap-4" novalidate>
  <div class="flex flex-col gap-2">
    <h1 class={headingClass}>{heading}</h1>
    {#if subheading}
      <p class={cn("leading-relaxed", subheadingClass)}>{subheading}</p>
    {/if}
  </div>

  {#if serverError}
    <p role="alert" aria-live="assertive" class="rounded-control border border-destructive/30 bg-destructive/5 px-3 py-2 text-sm text-destructive">
      {serverError}
    </p>
  {:else if successNotice}
    <p role="status" aria-live="polite" class="rounded-control border border-brand/30 bg-brand/10 px-3 py-2 text-sm text-brand-ink">
      {successNotice}
    </p>
  {/if}

  <div class="flex flex-col gap-4">
    {#if children}{@render children()}{/if}
  </div>

  <Button
    type="submit"
    variant="accent"
    disabled={pending}
    class="mt-1 h-9 min-h-0 w-full rounded-control bg-brand px-4 text-sm font-medium text-on-brand hover:bg-brand/90"
  >
    {pending ? copy.pleaseWait : submitLabel}
  </Button>

  {#if footer}
    <div class="flex flex-col gap-2 text-center text-sm text-muted-foreground">
      {@render footer()}
    </div>
  {/if}
</form>
