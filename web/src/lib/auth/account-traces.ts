export const ACCOUNT_KEY_PREFIXES: readonly string[] = [
  "easyquran.preferences.",
  "easyquran.device-view.",
  "easyquran.goals.",
  "easyquran.notes.",
  "easyquran.sessions.",
  "easyquran.bookmarks.user.",
  "easyquran.bookmarks.last-folder.",
  "easyquran.sync.clock.",
  "easyquran.device.registered.",
  "easyquran.device.id.",
  "easyquran.analytics.queue.",
];

const OWNER_SEGMENT = /^\d+(?=$|\.)/;

function accountIdIn(key: string): number | null {
  for (const prefix of ACCOUNT_KEY_PREFIXES) {
    if (!key.startsWith(prefix)) continue;
    const match = OWNER_SEGMENT.exec(key.slice(prefix.length));
    if (match !== null) return Number(match[0]);
  }
  return null;
}

export function accountIdsOnDevice(): readonly number[] {
  const ids = new Set<number>();
  try {
    for (let index = 0; index < localStorage.length; index += 1) {
      const id = accountIdIn(localStorage.key(index) ?? "");
      if (id !== null) ids.add(id);
    }
  } catch {}
  return [...ids];
}
