import { browser } from "$app/env";

import type { JsonValue } from "#lib/storage/decoders.js";

export function readJSON(key: string): JsonValue | undefined {
  if (!browser) return undefined;
  try {
    const raw = localStorage.getItem(key);
    if (raw == null) return undefined;
    const parsed: JsonValue = JSON.parse(raw);
    return parsed;
  } catch {
    return undefined;
  }
}

export function writeJSON(key: string, value: unknown): void {
  if (!browser) return;
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {}
}

export function tryWriteJSON(key: string, value: unknown): boolean {
  if (!browser) return true;
  try {
    localStorage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

export function removeJSON(key: string): void {
  if (!browser) return;
  try {
    localStorage.removeItem(key);
  } catch {}
}

export type StorageArea = "local" | "session";

// why: reaching for localStorage/sessionStorage itself throws when the browser blocks site data.
export function readRaw(area: StorageArea, key: string): string | null {
  if (!browser) return null;
  try {
    return (area === "local" ? localStorage : sessionStorage).getItem(key);
  } catch {
    return null;
  }
}

export function writeRaw(area: StorageArea, key: string, value: string): void {
  if (!browser) return;
  try {
    (area === "local" ? localStorage : sessionStorage).setItem(key, value);
  } catch {}
}

export function removeRaw(area: StorageArea, key: string): void {
  if (!browser) return;
  try {
    (area === "local" ? localStorage : sessionStorage).removeItem(key);
  } catch {}
}

export function isFutureSchema(raw: unknown, current: number): boolean {
  if (typeof raw !== "object" || raw === null || !("v" in raw)) return false;
  return raw.v !== current;
}

export function onStorageKey(key: string, handler: () => void): () => void {
  if (!browser) return () => {};
  const listener = (e: StorageEvent) => {
    if (e.key === key) handler();
  };
  window.addEventListener("storage", listener);
  return () => window.removeEventListener("storage", listener);
}

export function onPageHide(handler: () => void): () => void {
  if (!browser) return () => {};
  window.addEventListener("pagehide", handler);
  return () => window.removeEventListener("pagehide", handler);
}
