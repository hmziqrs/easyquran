import { authState } from "#lib/auth/auth-state.svelte.js";
import { readRaw, removeRaw, writeRaw } from "#lib/storage/index.js";
import { newEntityId } from "#lib/sync/ids.js";

function keyFor(owner: string): string {
  return `easyquran.device.id.${owner}`;
}

const memory = new Map<string, string>();

const ephemeral = new Map<string, string>();

export function isMinorOwner(owner: string): boolean {
  const user = authState.user;
  return user !== null && user.is_minor === true && String(user.id) === owner;
}

export function deviceIdFor(owner: string): string {
  if (isMinorOwner(owner)) {
    const existing = ephemeral.get(owner) ?? crypto.randomUUID();
    ephemeral.set(owner, existing);
    return existing;
  }
  const key = keyFor(owner);
  const stored = readRaw("local", key);
  if (stored !== null && stored.length > 0) return stored;
  const minted = memory.get(key) ?? newEntityId();
  memory.set(key, minted);
  writeRaw("local", key, minted);
  return minted;
}

export function setDeviceIdFor(owner: string, id: string): void {
  const key = keyFor(owner);
  memory.set(key, id);
  writeRaw("local", key, id);
}

export function forgetDeviceIdFor(owner: string): void {
  const key = keyFor(owner);
  memory.delete(key);
  ephemeral.delete(owner);
  removeRaw("local", key);
}
