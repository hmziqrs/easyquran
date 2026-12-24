<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { Dialog as DialogPrimitive } from "bits-ui";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { commandPalette } from "#lib/stores/command-palette.svelte.js";
  import { localeSuggest } from "#lib/i18n/locale-suggest.svelte.js";
  import { UI_LOCALES, uiDirection } from "#lib/i18n/locales.js";
  import {
    locale_suggest_accept,
    locale_suggest_body,
    locale_suggest_close,
    locale_suggest_dismiss,
    locale_suggest_title,
  } from "#lib/i18n/m/chrome.js";

  const INITIAL_DELAY_MS = 1500;

  let dialogElement = $state<HTMLElement | null>(null);

  // why: the close button is a tooltip trigger, so auto-focusing it opens a tooltip that swallows the first Escape.
  function focusDialog(event: Event): void {
    event.preventDefault();
    dialogElement?.focus();
  }

  const copy = $derived.by(() => {
    const target = localeSuggest.target;
    const name = { locale: target === null ? "" : UI_LOCALES[target].endonym };
    return {
      title: locale_suggest_title(name, { locale: localeSuggest.current }),
      body: locale_suggest_body(name, { locale: localeSuggest.current }),
      accept: locale_suggest_accept(name, { locale: localeSuggest.current }),
      dismiss: locale_suggest_dismiss(undefined, { locale: localeSuggest.current }),
      close: locale_suggest_close(undefined, { locale: localeSuggest.current }),
      direction: uiDirection(localeSuggest.current),
    };
  });

  $effect(() => {
    const busy = authModal.open || commandPalette.open;
    if (busy) untrack(() => localeSuggest.forceClose());
    else untrack(() => localeSuggest.retryIfArmed(location.pathname));
  });

  onMount(() => {
    localeSuggest.hydrate();
    let timer: ReturnType<typeof setTimeout> | null = null;
    let secondFrame = 0;
    const firstFrame = requestAnimationFrame(() => {
      secondFrame = requestAnimationFrame(() => {
        timer = setTimeout(() => localeSuggest.evaluate(location.pathname), INITIAL_DELAY_MS);
      });
    });
    const offStorage = localeSuggest.subscribeExternal();
    return () => {
      cancelAnimationFrame(firstFrame);
      cancelAnimationFrame(secondFrame);
      if (timer !== null) clearTimeout(timer);
      offStorage();
    };
  });
</script>

{#if localeSuggest.open}
  <DialogPrimitive.Root open onOpenChange={(open) => localeSuggest.onDialogOpenChange(open)}>
    <DialogPrimitive.Portal>
      <DialogPrimitive.Overlay
        data-slot="locale-suggest-overlay"
        class="fixed inset-0 z-[92] bg-background/60 backdrop-blur-sm data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=closed]:animate-out data-[state=closed]:fade-out-0"
      />
      <DialogPrimitive.Content
        bind:ref={dialogElement}
        onOpenAutoFocus={focusDialog}
        data-slot="locale-suggest-dialog"
        lang={localeSuggest.current}
        dir={copy.direction}
        onEscapeKeydown={() => localeSuggest.noteCloseIntent("escape")}
        onInteractOutside={() => localeSuggest.noteCloseIntent("overlay")}
        class="fixed left-1/2 top-1/2 z-[93] w-[calc(100vw-2rem)] max-w-[400px] -translate-x-1/2 -translate-y-1/2 overflow-hidden rounded-card border border-border bg-popover p-6 outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=closed]:animate-out data-[state=closed]:fade-out-0"
      >
        <TooltipProvider delayDuration={400}>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <DialogPrimitive.Close
                  {...props}
                  onclick={() => localeSuggest.noteCloseIntent("close_icon")}
                  class="absolute end-3.5 top-3.5 z-10 inline-flex size-9 items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                  aria-label={copy.close}><Icon name="x" size={18} /></DialogPrimitive.Close
                >
              {/snippet}
            </TooltipTrigger>
            <TooltipContent class="z-[100]">{copy.close}</TooltipContent>
          </Tooltip>
        </TooltipProvider>
        <DialogPrimitive.Title class="pe-12 text-base font-medium text-foreground"
          >{copy.title}</DialogPrimitive.Title
        >
        <DialogPrimitive.Description class="mt-1 text-sm text-foreground-secondary"
          >{copy.body}</DialogPrimitive.Description
        >
        <div class="mt-6 flex flex-wrap justify-end gap-2">
          <button
            type="button"
            onclick={() => localeSuggest.dismiss("button")}
            class="inline-flex h-9 items-center justify-center rounded-control border border-border bg-transparent px-4 text-sm font-medium text-foreground-secondary transition-colors duration-150 hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
            >{copy.dismiss}</button
          >
          <a
            href={localeSuggest.href}
            hreflang={localeSuggest.target ?? undefined}
            lang={localeSuggest.target ?? undefined}
            data-sveltekit-reload
            onclick={() => localeSuggest.accept()}
            class="inline-flex h-9 items-center justify-center rounded-control bg-brand px-4 text-sm font-medium text-on-brand transition-colors duration-150 hover:bg-brand/90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
            >{copy.accept}</a
          >
        </div>
      </DialogPrimitive.Content>
    </DialogPrimitive.Portal>
  </DialogPrimitive.Root>
{/if}
