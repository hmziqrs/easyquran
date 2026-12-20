<script lang="ts">
  import { onMount } from "svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { readingAnalytics } from "#lib/analytics/reading-analytics.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import {
    GOAL_PRESETS,
    addDays,
    calendarDays,
    draftError,
    goalProgress,
    presetDraft,
    streakOf,
    windowEnd,
    type GoalDraftError,
    type GoalKind,
    type GoalPreset,
    type GoalProgress,
    type GoalState,
    type ReadingDay,
    type ReadingGoal,
  } from "#lib/goals/goal-progress.js";
  import { goals } from "#lib/goals/store.svelte.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import {
    reader_goals_calendar,
    reader_goals_create,
    reader_goals_custom_heading,
    reader_goals_day_none,
    reader_goals_day_read,
    reader_goals_end_label,
    reader_goals_error_dates,
    reader_goals_error_limit,
    reader_goals_error_minutes,
    reader_goals_error_span,
    reader_goals_kind,
    reader_goals_kind_finish,
    reader_goals_kind_minutes,
    reader_goals_local_note,
    reader_goals_minutes_label,
    reader_goals_minutes_note,
    reader_goals_none,
    reader_goals_pause,
    reader_goals_per_day,
    reader_goals_preset_finish_30,
    reader_goals_preset_finish_365,
    reader_goals_preset_minutes,
    reader_goals_progress_minutes,
    reader_goals_progress_verses,
    reader_goals_remove,
    reader_goals_resume,
    reader_goals_start_heading,
    reader_goals_start_label,
    reader_goals_state_active,
    reader_goals_state_completed,
    reader_goals_state_ended,
    reader_goals_state_paused,
    reader_goals_streak,
    reader_goals_title,
    reader_goals_unavailable,
    reader_goals_window,
  } from "#lib/i18n/m/reader.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { todayLocal } from "#lib/quran/engagement-state.js";

  let { locale }: { locale: UiLocale } = $props();

  const msg = $derived({ locale });
  const HISTORY_DAYS = 400;
  const CALENDAR_WEEKS = 5;

  let today = $state(todayLocal(preferences.now()));
  let days = $state.raw<readonly ReadingDay[] | null>(null);
  let loaded = $state(false);
  let customOpen = $state(false);
  let error = $state<GoalDraftError | null>(null);

  let customKind = $state<GoalKind>("daily_minutes");
  let customMinutes = $state(15);
  let customStart = $state("");
  let customEnd = $state("");

  const signedIn = $derived(authState.status === "authenticated" && authState.user !== null);
  const list = $derived(goals.entries);
  const streak = $derived(days === null ? 0 : streakOf(days, today));
  const readDays = $derived(new Set((days ?? []).filter((d) => d.ayahsRead > 0).map((d) => d.localDay)));
  const cells = $derived(calendarDays(today, CALENDAR_WEEKS));

  async function refresh(): Promise<void> {
    today = todayLocal(preferences.now());
    const result = await readingAnalytics.fetchDays(addDays(today, -(HISTORY_DAYS - 1)), today);
    days = result;
    loaded = true;
  }

  onMount(() => {
    customStart = todayLocal(preferences.now());
    customEnd = addDays(todayLocal(preferences.now()), 29);
    void refresh();
  });

  function progressOf(goal: ReadingGoal): GoalProgress | null {
    if (days === null) return null;
    return goalProgress(goal, days, today);
  }

  function errorText(problem: GoalDraftError): string {
    if (problem === "dates") return reader_goals_error_dates(undefined, msg);
    if (problem === "span") return reader_goals_error_span(undefined, msg);
    if (problem === "minutes") return reader_goals_error_minutes(undefined, msg);
    return reader_goals_error_limit(undefined, msg);
  }

  function stateText(state: GoalState): string {
    if (state === "paused") return reader_goals_state_paused(undefined, msg);
    if (state === "completed") return reader_goals_state_completed(undefined, msg);
    if (state === "ended") return reader_goals_state_ended(undefined, msg);
    return reader_goals_state_active(undefined, msg);
  }

  function presetLabel(preset: GoalPreset): string {
    if (preset === "minutes_30") return reader_goals_preset_minutes(undefined, msg);
    if (preset === "finish_30") return reader_goals_preset_finish_30(undefined, msg);
    return reader_goals_preset_finish_365(undefined, msg);
  }

  function startPreset(preset: GoalPreset): void {
    error = goals.add(presetDraft(preset, today));
  }

  function addCustom(): void {
    error = goals.add({
      kind: customKind,
      dailyMinutes: customKind === "daily_minutes" ? customMinutes : null,
      startDay: customStart,
      endDay: customEnd,
    });
  }

  const customProblem = $derived(
    draftError(
      {
        kind: customKind,
        dailyMinutes: customKind === "daily_minutes" ? customMinutes : null,
        startDay: customStart,
        endDay: customEnd,
      },
      list.length,
    ),
  );

  function togglePause(goal: ReadingGoal): void {
    if (goal.pausedFrom === null) goals.pause(goal.id, today);
    else goals.resume(goal.id, today);
  }

  function percent(done: number, target: number): number {
    if (target <= 0) return 0;
    return Math.min(100, Math.round((done / target) * 100));
  }

  function progressText(goal: ReadingGoal, progress: GoalProgress): string {
    const done = Math.round(progress.done).toLocaleString(locale);
    const target = Math.round(progress.target).toLocaleString(locale);
    if (goal.kind === "finish_quran") {
      return reader_goals_progress_verses({ done, target }, msg);
    }
    return reader_goals_progress_minutes({ done, target }, msg);
  }

  function dayLabel(day: string): string {
    return `${day}: ${readDays.has(day) ? reader_goals_day_read(undefined, msg) : reader_goals_day_none(undefined, msg)}`;
  }

  const fieldClass =
    "h-9 rounded-control border border-border bg-background px-3 text-sm text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
  const pillBtn =
    "inline-flex h-9 items-center rounded-control border border-border px-3 text-xs font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
</script>

<section class="flex flex-col gap-4 rounded-card border border-border p-6" aria-labelledby="goals-heading">
  <div class="flex items-center justify-between gap-3">
    <h3 id="goals-heading" class="text-sm font-medium text-muted-foreground">{reader_goals_title(undefined, msg)}</h3>
    {#if loaded && days !== null}
      <span class="text-xs font-medium text-foreground tabular-nums">{reader_goals_streak({ count: streak }, msg)}</span>
    {/if}
  </div>

  {#if !signedIn}
    <p class="text-xs text-muted-foreground">{reader_goals_local_note(undefined, msg)}</p>
  {/if}

  {#if loaded && days === null}
    <p class="text-sm text-destructive" role="alert">{reader_goals_unavailable(undefined, msg)}</p>
  {:else if !loaded}
    <div class="flex flex-col gap-2" aria-busy="true">
      <div class="h-4 w-32 animate-pulse rounded-control bg-foreground/10"></div>
      <div class="h-24 w-full max-w-xs animate-pulse rounded-control bg-foreground/10"></div>
    </div>
  {:else}
    <div class="flex flex-col gap-2">
      <h4 class="text-xs font-medium text-muted-foreground">{reader_goals_calendar(undefined, msg)}</h4>
      <ol class="grid max-w-xs grid-cols-7 gap-1" aria-label={reader_goals_calendar(undefined, msg)}>
        {#each cells as day (day)}
          <li
            title={dayLabel(day)}
            aria-label={dayLabel(day)}
            class={[
              "flex size-9 items-center justify-center rounded-control text-xs tabular-nums",
              readDays.has(day)
                ? "bg-brand font-medium text-on-brand"
                : "border border-border text-muted-foreground",
            ]}
          >
            {Number(day.slice(8, 10))}
          </li>
        {/each}
      </ol>
    </div>

    <div>
      {#if list.length === 0}
        <p class="text-sm text-muted-foreground">{reader_goals_none(undefined, msg)}</p>
      {:else}
        <ul class="flex flex-col gap-3">
          {#each list as goal (goal.id)}
            {const progress = $derived(progressOf(goal))}
            <li class="flex flex-col gap-2 rounded-card border border-border p-4">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="text-sm font-medium text-foreground">
                  {goal.kind === "finish_quran"
                    ? reader_goals_kind_finish(undefined, msg)
                    : reader_goals_per_day({ minutes: goal.dailyMinutes ?? 0 }, msg)}
                </span>
                {#if progress !== null}
                  <Tag tone={progress.state === "active" || progress.state === "completed" ? "brand" : undefined}>
                    {stateText(progress.state)}
                  </Tag>
                {/if}
              </div>
              <p class="text-xs text-muted-foreground">
                {reader_goals_window({ start: goal.startDay, end: windowEnd(goal, today) }, msg)}
              </p>
              {#if progress !== null}
                <div
                  role="progressbar"
                  aria-label={progressText(goal, progress)}
                  aria-valuemin={0}
                  aria-valuemax={Math.round(progress.target)}
                  aria-valuenow={Math.round(Math.min(progress.done, progress.target))}
                  class="h-2 w-full overflow-hidden rounded-pill bg-foreground/10"
                >
                  <div class="h-full rounded-pill bg-brand" style="width: {percent(progress.done, progress.target)}%"></div>
                </div>
                <p class="text-xs tabular-nums text-muted-foreground">{progressText(goal, progress)}</p>
              {/if}
              {#if goal.kind === "daily_minutes"}
                <p class="text-xs text-muted-foreground">{reader_goals_minutes_note(undefined, msg)}</p>
              {/if}
              <div class="flex flex-wrap gap-2">
                <button
                  type="button"
                  class={pillBtn}
                  onclick={() => togglePause(goal)}
                >
                  {goal.pausedFrom === null ? reader_goals_pause(undefined, msg) : reader_goals_resume(undefined, msg)}
                </button>
                <button
                  type="button"
                  class={pillBtn}
                  onclick={() => goals.remove(goal.id)}
                >
                  {reader_goals_remove(undefined, msg)}
                </button>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <div class="flex flex-col gap-4 border-t border-border pt-4">
      <div class="flex flex-col gap-2">
        <h4 class="text-xs font-medium text-muted-foreground">{reader_goals_start_heading(undefined, msg)}</h4>
        <div class="flex flex-wrap gap-2">
          {#each GOAL_PRESETS as preset (preset)}
            <button
              type="button"
              class={pillBtn}
              onclick={() => startPreset(preset)}
            >
              {presetLabel(preset)}
            </button>
          {/each}
        </div>
      </div>

      <div>
        <button
          type="button"
          class={pillBtn}
          aria-expanded={customOpen}
          onclick={() => (customOpen = !customOpen)}
        >
          {reader_goals_custom_heading(undefined, msg)}
        </button>
      </div>

      {#if customOpen}
      <form
        class="grid gap-3 sm:grid-cols-2"
        onsubmit={(event) => {
          event.preventDefault();
          addCustom();
        }}
      >
        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          {reader_goals_kind(undefined, msg)}
          <select bind:value={customKind} class={fieldClass}>
            <option value="daily_minutes">{reader_goals_kind_minutes(undefined, msg)}</option>
            <option value="finish_quran">{reader_goals_kind_finish(undefined, msg)}</option>
          </select>
        </label>
        {#if customKind === "daily_minutes"}
          <label class="flex flex-col gap-1 text-xs text-muted-foreground">
            {reader_goals_minutes_label(undefined, msg)}
            <input
              type="number"
              min="1"
              max="600"
              step="1"
              bind:value={customMinutes}
              class={fieldClass}
            />
          </label>
        {/if}
        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          {reader_goals_start_label(undefined, msg)}
          <input type="date" bind:value={customStart} class={fieldClass} />
        </label>
        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          {reader_goals_end_label(undefined, msg)}
          <input type="date" bind:value={customEnd} class={fieldClass} />
        </label>
        <div class="flex flex-wrap items-center gap-3 sm:col-span-2">
          <button
            type="submit"
            disabled={customProblem !== null}
            class="inline-flex h-9 items-center rounded-control bg-brand px-4 text-sm font-medium text-on-brand transition-colors hover:bg-brand/90 disabled:opacity-50"
          >
            {reader_goals_create(undefined, msg)}
          </button>
          {#if customProblem !== null}
            <span class="text-xs text-muted-foreground">{errorText(customProblem)}</span>
          {/if}
        </div>
      </form>
      {/if}

      {#if error !== null}
        <p class="text-xs text-destructive" role="alert">{errorText(error)}</p>
      {/if}
    </div>
  {/if}
</section>
