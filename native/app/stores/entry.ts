import { EqRoutes, type EnterIntent } from "eq-native";

import { versePath } from "../features/bookmarks/library";
import { openRoute } from "../shell/router";
import { getSync } from "./app";

const INTENT_TTL_MS = 15_000;

export interface ResumeThread {
  id: string;
  surah: number;
  ayah: number;
  sourceId: string | null;
}

let pending: { intent: EnterIntent; at: number } | null = null;
let currentPath: string | null = null;
let previousPath: string | null = null;

export function markResume(threadId: string): void {
  pending = { intent: { origin: "resume", threadId }, at: Date.now() };
}

export function openThread(thread: ResumeThread): void {
  markResume(thread.id);
  openRoute(versePath(thread.surah, thread.ayah, thread.sourceId));
}

export function consumeEntry(): EnterIntent | null {
  const entry = pending;
  pending = null;
  if (entry === null || Date.now() - entry.at > INTENT_TTL_MS) return null;
  return entry.intent;
}

export function noteRoute(path: string): void {
  if (path === currentPath) return;
  previousPath = currentPath;
  currentPath = path;
}

export function cameFromReader(): boolean {
  if (previousPath === null) return false;
  return EqRoutes.parsePath(previousPath)?.kind === "reader";
}

export function resumeThreadOf(value: unknown): ResumeThread | null {
  if (typeof value !== "object" || value === null) return null;
  const row = value as Record<string, unknown>;
  if (typeof row.id !== "string" || typeof row.surah !== "number" || typeof row.ayah !== "number") return null;
  const sourceId = typeof row.sourceId === "string" ? row.sourceId : null;
  return { id: row.id, surah: row.surah, ayah: row.ayah, sourceId };
}

export async function resumeTarget(): Promise<ResumeThread | null> {
  const sync = getSync();
  return resumeThreadOf(await sync.currentThread()) ?? resumeThreadOf(await sync.latestThread());
}
