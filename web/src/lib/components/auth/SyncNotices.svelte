<script lang="ts">
  import { untrack } from "svelte";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import {
    consumeSignOutNotice,
    signOutNoticeArmed,
  } from "#lib/auth/sign-out-notice.svelte.js";
  import {
    auth_session_expired_banner,
    auth_sign_in,
    auth_sign_out_unsynced_note,
  } from "#lib/i18n/m/auth.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { getLocale } from "#lib/paraglide/runtime.js";

  // SAFETY: paraglide is compiled for exactly the UI locales (en/ar in messages/), so getLocale() only ever returns a UiLocale at runtime.
  const locale = getLocale() as UiLocale;
  const options = { locale } as const;

  const copy = {
    expired: auth_session_expired_banner(undefined, options),
    signIn: auth_sign_in(undefined, options),
    signOutNote: auth_sign_out_unsynced_note(undefined, options),
  };

  const expired = $derived(authState.sessionExpired);

  let showSignOutNote = $state(false);
  const SIGN_OUT_NOTE_MS = 8000;
  // why: Svelte's untrack only skips read-tracking, not write-invalidation, so consuming the armed signal would re-run this effect and cancel the timer.
  let noticed = false;

  $effect(() => {
    const armed = signOutNoticeArmed();
    if (!armed) {
      noticed = false;
      return;
    }
    if (noticed) return;
    noticed = true;
    showSignOutNote = true;
    const timer = setTimeout(() => {
      showSignOutNote = false;
      untrack(() => consumeSignOutNotice());
    }, SIGN_OUT_NOTE_MS);
    return () => clearTimeout(timer);
  });

  function openSignIn(): void {
    authModal.show("login");
  }
</script>

{#if expired || showSignOutNote}
  <div
    role="status"
    aria-live="polite"
    class="fixed left-1/2 top-4 z-[90] flex w-[min(92vw,420px)] -translate-x-1/2 flex-col gap-2"
  >
    {#if expired}
      <div
        class="flex items-center justify-between gap-3 rounded-card border border-border bg-popover/95 p-4 backdrop-blur-md"
      >
        <p class="text-sm text-foreground">{copy.expired}</p>
        <button
          type="button"
          onclick={openSignIn}
          class="h-9 shrink-0 rounded-control bg-brand px-3 text-sm font-medium text-on-brand transition-colors hover:bg-brand/90"
        >
          {copy.signIn}
        </button>
      </div>
    {/if}
    {#if showSignOutNote}
      <p
        class="rounded-card border border-border bg-popover/95 p-4 text-xs leading-relaxed text-muted-foreground backdrop-blur-md"
      >
        {copy.signOutNote}
      </p>
    {/if}
  </div>
{/if}
