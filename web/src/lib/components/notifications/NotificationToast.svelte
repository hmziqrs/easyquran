<script lang="ts">
  import { notifications } from "#lib/stores/notifications.svelte.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import type { Attachment } from "svelte/attachments";

  function dismiss(): void {
    notifications.clearMessage();
  }

  const autoDismiss: Attachment<HTMLElement> = (node) => {
    let timer: ReturnType<typeof setTimeout> | null = null;
    const arm = () => {
      timer = setTimeout(dismiss, 7000);
    };
    const pause = () => {
      if (timer) {
        clearTimeout(timer);
        timer = null;
      }
    };
    node.addEventListener("focusin", pause);
    node.addEventListener("focusout", arm);
    arm();
    return () => {
      pause();
      node.removeEventListener("focusin", pause);
      node.removeEventListener("focusout", arm);
    };
  };
</script>

{#if notifications.lastMessage}
  {#key notifications.messageSeq}
    {const n = $derived(notifications.lastMessage.notification)}
    {const data = $derived(notifications.lastMessage.data ?? {})}
    {const title = $derived(n?.title ?? "EasyQuran")}
    {const body = $derived(n?.body ?? "")}
    {const url = $derived(typeof data.url === "string" ? data.url : undefined)}

    <div
      {@attach autoDismiss}
      role="status"
      aria-live="polite"
      class="fixed left-1/2 top-4 z-[1001] flex w-[min(92vw,380px)] -translate-x-1/2 items-start gap-3 rounded-card border border-border-strong bg-popover/95 p-4 backdrop-blur-md"
    >
      <div class="flex size-8 shrink-0 items-center justify-center rounded-control bg-primary-soft text-primary">
        <span class="text-base leading-none" aria-hidden="true">✦</span>
      </div>
      <div class="min-w-0 flex-1">
        <p class="truncate text-sm font-medium text-foreground">{title}</p>
        {#if body}
          <p class="mt-1 line-clamp-2 text-xs text-foreground-secondary">{body}</p>
        {/if}
        {#if url}
          <a
            href={url}
            onclick={dismiss}
            class="mt-2 inline-block text-xs text-primary underline underline-offset-2 hover:text-primary/80"
          >
            Open
          </a>
        {/if}
      </div>
      <TooltipProvider delayDuration={400}>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                onclick={dismiss}
                aria-label="Dismiss notification"
                class="inline-flex size-9 shrink-0 items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring">✕</button
              >
            {/snippet}
          </TooltipTrigger>
          <TooltipContent class="z-[1010]">Dismiss notification</TooltipContent>
        </Tooltip>
      </TooltipProvider>
    </div>
  {/key}
{/if}
