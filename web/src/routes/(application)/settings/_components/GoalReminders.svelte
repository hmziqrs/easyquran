<script lang="ts">
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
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
  import SettingSwitch from "./SettingSwitch.svelte";

  let {
    copy,
  }: {
    copy: SettingsCopy["privacy"]["reminders"];
  } = $props();

  const field =
    "h-9 rounded-control border border-border bg-transparent px-3 text-sm text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:opacity-50";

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

<SettingRow
  label={copy.heading}
  description={signedIn ? copy.intro : copy.signedOut}
  for={signedIn ? "goal-reminders-enabled" : undefined}
  orientation="horizontal"
>
  {#if signedIn}
    <SettingSwitch
      id="goal-reminders-enabled"
      checked={enabled}
      disabled={busy}
      onToggle={() => void onToggleEnabled()}
    />
  {/if}
</SettingRow>

{#if signedIn}
  <div class="flex flex-col gap-4 px-4 py-4 sm:px-6">
    {#if loadFailed}
      <Notice tone="destructive" title={copy.loadError} role="alert" />
    {/if}

    <div class="flex flex-wrap items-end gap-6">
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

      <div class="flex h-9 items-center gap-3">
        <label class="text-sm font-medium text-foreground" for="goal-reminder-quiet">
          {copy.quiet}
        </label>
        <SettingSwitch
          id="goal-reminder-quiet"
          checked={quietOn}
          disabled={busy}
          onToggle={onQuietToggle}
        />
      </div>

      {#if quietOn}
        <label
          class="flex flex-col gap-1 text-xs text-muted-foreground"
          for="goal-reminder-quiet-from"
        >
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
        <label
          class="flex flex-col gap-1 text-xs text-muted-foreground"
          for="goal-reminder-quiet-until"
        >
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
  </div>
{/if}
