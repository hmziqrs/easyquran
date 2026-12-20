import { authState } from "#lib/auth/auth-state.svelte.js";
import { consent } from "#lib/stores/consent.svelte.js";

export function startMinorGate(): () => void {
  return $effect.root(() => {
    $effect(() => {
      consent.setMinorAccount(authState.user?.is_minor === true);
      if (authState.status !== "unknown") consent.markAuthResolved();
    });
  });
}
