<script lang="ts">
  import { Notice } from "@hmziqrs/brand-svelte";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import { loadReminder, saveReminder } from "#lib/reminders/api.js";
  import {
    clockFromMinutes,
    DEFAULT_REMINDER_MINUTE,
    deviceTimeZone,
    minutesFromClock,
    scheduleProblem,
    type ReminderSchedule,
  } from "#lib/reminders/schedule.js";
  import { notifications } from "#lib/stores/notifications.svelte.js";
  import { cn } from "#lib/utils.js";

  let {
    copy,
    onLabel,
    offLabel,
  }: {
    copy: SettingsCopy["privacy"]["reminders"];
    onLabel: string;
    offLabel: string;
  } = $props();

  const toggle = "rounded-pill border px-4 py-2 text-sm font-medium transition-colors duration-150";
  const on = "border-primary bg-primary-soft text-foreground";
  const off =
    "border-border text-foreground-secondary hover:border-border-strong hover:text-foreground";
  const field =
    "rounded-control border border-border bg-background-subtle px-3 py-2 text-sm text-foreground";

  const signedIn = $derived(authState.status === "authenticated");

  let saved = $state.raw<ReminderSchedule | null>(null);
  let loadFailed = $state(false);
  let busy = $state(false);
  let problemText = $state<string | null>(null);

  let reminderClock = $state(clockFromMinutes(DEFAULT_REMINDER_MINUTE));
  let quietOn = $state(false);
  let quietFromClock = $state("22:00");
  let quietUntilClock = $state("07:00");

  const enabled = $derived(saved?.enabled ?? false);
  const zone = $derived(saved?.timeZone ?? deviceTimeZone());

  let requested = false;

  $effect(() => {
    if (!signedIn || requested) return;
    requested = true;
    void load();
  });

  function applySchedule(schedule: ReminderSchedule): void {
    saved = schedule;
    reminderClock = clockFromMinutes(schedule.reminderMinute);
    quietOn = schedule.quietStartMinute !== null && schedule.quietEndMinute !== null;
    if (schedule.quietStartMinute !== null) quietFromClock = clockFromMinutes(schedule.quietStartMinute);
    if (schedule.quietEndMinute !== null) quietUntilClock = clockFromMinutes(schedule.quietEndMinute);
  }

  async function load(): Promise<void> {
    const res = await loadReminder();
    if (!res.ok) {
      loadFailed = true;
      return;
    }
    if (res.schedule !== null) applySchedule(res.schedule);
  }

  function draft(nextEnabled: boolean): ReminderSchedule | null {
    const reminderMinute = minutesFromClock(reminderClock);
    if (reminderMinute === null) return null;
    const quietStartMinute = quietOn ? minutesFromClock(quietFromClock) : null;
    const quietEndMinute = quietOn ? minutesFromClock(quietUntilClock) : null;
    if (quietOn && (quietStartMinute === null || quietEndMinute === null)) return null;
    return {
      enabled: nextEnabled,
      timeZone: zone,
      reminderMinute,
      quietStartMinute,
      quietEndMinute,
    };
  }

  async function persist(nextEnabled: boolean): Promise<void> {
    problemText = null;
    const next = draft(nextEnabled);
    if (next === null) {
      problemText = copy.invalid;
      return;
    }
    if (scheduleProblem(next) !== null) {
      problemText = copy.invalid;
      return;
    }
    busy = true;
    try {
      const res = await saveReminder(next);
      if (res.ok) {
        applySchedule(res.schedule);
      } else {
        problemText = copy.error;
      }
    } finally {
      busy = false;
    }
  }

  async function onToggleEnabled(): Promise<void> {
    if (busy) return;
    if (!enabled) {
      busy = true;
      let subscribed = false;
      try {
        subscribed = notifications.subscribed || (await notifications.subscribe());
      } finally {
        busy = false;
      }
      if (!subscribed) {
        problemText = copy.needsPush;
        return;
      }
    }
    await persist(!enabled);
  }

  function onQuietToggle(): void {
    if (busy) return;
    quietOn = !quietOn;
    if (quietOn) return;
    void persist(enabled);
  }
</script>

<div class="flex flex-col gap-3 px-4 py-4 sm:px-6">
  <div class="flex flex-wrap items-center justify-between gap-4">
    <div class="flex min-w-0 flex-col gap-1">
      <h3 class="text-sm font-medium text-foreground">{copy.heading}</h3>
      <p class="text-sm text-muted-foreground">{copy.intro}</p>
    </div>
    {#if signedIn}
      <button
        type="button"
        aria-pressed={enabled}
        disabled={busy}
        onclick={onToggleEnabled}
        class={cn(toggle, "shrink-0", enabled ? on : off, busy && "cursor-not-allowed opacity-50")}
      >
        {enabled ? onLabel : offLabel}
      </button>
    {/if}
  </div>

  {#if !signedIn}
    <p class="text-sm text-muted-foreground">{copy.signedOut}</p>
  {:else}
    {#if loadFailed}
      <Notice tone="destructive" title={copy.loadError} role="alert" />
    {/if}

    <div class="flex flex-wrap items-end gap-x-6 gap-y-3">
      <label class="flex flex-col gap-1 text-xs text-muted-foreground" for="goal-reminder-time">
        {copy.time}
        <input
          id="goal-reminder-time"
          type="time"
          bind:value={reminderClock}
          disabled={busy}
          onchange={() => void persist(enabled)}
          class={field}
        />
      </label>

      <button
        type="button"
        aria-pressed={quietOn}
        disabled={busy}
        onclick={onQuietToggle}
        class={cn(toggle, "shrink-0", quietOn ? on : off)}
      >
        {copy.quiet}
      </button>

      {#if quietOn}
        <label class="flex flex-col gap-1 text-xs text-muted-foreground" for="goal-reminder-quiet-from">
          {copy.quietFrom}
          <input
            id="goal-reminder-quiet-from"
            type="time"
            bind:value={quietFromClock}
            disabled={busy}
            onchange={() => void persist(enabled)}
            class={field}
          />
        </label>
        <label class="flex flex-col gap-1 text-xs text-muted-foreground" for="goal-reminder-quiet-until">
          {copy.quietUntil}
          <input
            id="goal-reminder-quiet-until"
            type="time"
            bind:value={quietUntilClock}
            disabled={busy}
            onchange={() => void persist(enabled)}
            class={field}
          />
        </label>
      {/if}
    </div>

    <p class="text-xs text-muted-foreground">{copy.zone(zone)}</p>
    {#if problemText !== null}
      <Notice tone="destructive" title={problemText} role="alert" />
    {/if}
  {/if}
</div>
