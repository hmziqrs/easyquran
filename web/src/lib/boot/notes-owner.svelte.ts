import { untrack } from "svelte";

import { authState } from "#lib/auth/auth-state.svelte.js";
import { reader } from "#lib/stores/reader.svelte.js";

export function startNotesOwnerSync(): () => void {
  return $effect.root(() => {
    $effect(() => {
      void authState.status;
      void authState.user;
      untrack(() => reader.syncNotes());
    });
  });
}
