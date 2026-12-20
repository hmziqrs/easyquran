import { bookmarksDomainFor } from "#lib/bookmarks/domain.js";
import { sessionsDomainFor } from "#lib/sessions/domain.js";
import { syncEngine } from "#lib/sync/index.js";

let armed = $state(false);

export function signOutNoticeArmed(): boolean {
  return armed;
}

export function consumeSignOutNotice(): boolean {
  const wasArmed = armed;
  armed = false;
  return wasArmed;
}

export function clearSignOutNotice(): void {
  armed = false;
}

export function armSignOutNotice(
  userId: number | null,
  pendingFor: (domain: string) => number = (domain) => syncEngine.pendingFor(domain),
): void {
  if (userId === null) {
    armed = false;
    return;
  }
  armed = pendingFor(bookmarksDomainFor(userId)) > 0 || pendingFor(sessionsDomainFor(userId)) > 0;
}
