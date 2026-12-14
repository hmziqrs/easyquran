<script lang="ts">
  import { authClient } from "#lib/auth/auth-client.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_report_cancel,
    reader_report_contact,
    reader_report_description,
    reader_report_details,
    reader_report_failed,
    reader_report_send,
    reader_report_sending,
    reader_report_sent,
    reader_report_title,
    reader_report_too_long,
    reader_threads_close,
  } from "#lib/i18n/m/reader.js";
  import { buildReportPayload, REPORT_DETAILS_MAX } from "#lib/report/payload.js";

  type Status = "idle" | "invalid" | "too_long" | "sending" | "sent" | "error";

  let {
    open = $bindable(false),
    sourceId,
    verseKey,
  }: {
    open?: boolean;
    sourceId: string;
    verseKey: string;
  } = $props();

  const msg = { locale: appLocale() };
  let details = $state("");
  let contactEmail = $state("");
  let status = $state<Status>("idle");

  const isError = $derived(status === "error" || status === "invalid" || status === "too_long");

  const statusMessage = $derived.by(() => {
    if (status === "sent") return reader_report_sent(undefined, msg);
    if (status === "error" || status === "invalid") return reader_report_failed(undefined, msg);
    if (status === "too_long") return reader_report_too_long({ max: REPORT_DETAILS_MAX }, msg);
    return "";
  });

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (status === "sending" || status === "sent") return;
    const built = buildReportPayload({
      targetKind: "translation",
      targetId: `${sourceId}:${verseKey}`,
      reason: "other",
      details,
      contactEmail,
    });
    if (!built.ok) {
      status = built.error === "details_too_long" ? "too_long" : "invalid";
      return;
    }
    status = "sending";
    try {
      const res = await authClient.unsafeRequest("/report/v1/submit", {
        method: "POST",
        body: built.body,
      });
      status = res.ok ? "sent" : "error";
    } catch {
      status = "error";
    }
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content>
    <div class="flex items-start justify-between gap-3">
      <div class="flex min-w-0 flex-1 flex-col gap-2">
        <Dialog.Title>{reader_report_title(undefined, msg)}</Dialog.Title>
        <Dialog.Description>{reader_report_description(undefined, msg)}</Dialog.Description>
      </div>
      <TooltipProvider delayDuration={300}>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                onclick={() => (open = false)}
                aria-label={reader_threads_close(undefined, msg)}
                class="-me-1 -mt-1 flex size-9 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
              >
                <Icon name="x" size={16} />
              </button>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{reader_threads_close(undefined, msg)}</TooltipContent>
        </Tooltip>
      </TooltipProvider>
    </div>

    <form class="flex flex-col gap-4" onsubmit={submit}>
      <label class="flex flex-col gap-2 text-caption text-foreground-secondary">
        {reader_report_details(undefined, msg)}
        <Textarea bind:value={details} rows={4} class="resize-y" />
      </label>

      <label class="flex flex-col gap-2 text-caption text-foreground-secondary">
        {reader_report_contact(undefined, msg)}
        <Input type="email" autocomplete="email" maxlength={320} bind:value={contactEmail} />
      </label>

      {#if statusMessage !== ""}
        <p
          role={isError ? "alert" : "status"}
          class={isError ? "text-caption text-destructive" : "text-caption text-muted-foreground"}
        >
          {statusMessage}
        </p>
      {/if}

      <div class="flex flex-wrap justify-end gap-2">
        <Button type="button" variant="ghost" size="sm" onclick={() => (open = false)}>
          {reader_report_cancel(undefined, msg)}
        </Button>
        <Button type="submit" size="sm" disabled={status === "sending" || status === "sent"}>
          {status === "sending" ? reader_report_sending(undefined, msg) : reader_report_send(undefined, msg)}
        </Button>
      </div>
    </form>
  </Dialog.Content>
</Dialog.Root>
