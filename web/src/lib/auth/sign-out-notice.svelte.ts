type UnsyncedCounter = () => number;

let armed = $state(false);
let countUnsynced: UnsyncedCounter = () => 0;

export function setUnsyncedCounter(counter: UnsyncedCounter): void {
  countUnsynced = counter;
}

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

export function armSignOutNotice(userId: number | null, unsynced: UnsyncedCounter = countUnsynced): void {
  armed = userId !== null && unsynced() > 0;
}
