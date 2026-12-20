import type { ReadingThread } from "#lib/sessions/schema.js";

import type { HomeCard, SnippetCard } from "./cards.svelte.js";
import { slotStateFor } from "./schedule.js";

export function isTargetDone(card: HomeCard): boolean {
  return card.target !== undefined && card.count >= card.target;
}

function isDueNow(card: HomeCard, nowMs: number): boolean {
  const schedule = card.schedule;
  if (schedule === undefined) return false;
  return slotStateFor(schedule, nowMs)?.state === "due";
}

export function boundCardFor(
  thread: ReadingThread | null,
  cards: readonly HomeCard[],
  slug: string,
): SnippetCard | null {
  if (thread === null || thread.origin !== "card") return null;
  const ref = thread.originRef;
  if (ref === null || thread.scope !== `snippet:${slug}`) return null;
  const card = cards.find((entry) => entry.id === ref);
  if (card === undefined || card.kind !== "snippet" || card.slug !== slug) return null;
  return card;
}

export function nextZikrCard(
  cards: readonly HomeCard[],
  current: { readonly id: string; readonly slug: string },
  nowMs: number = Date.now(),
): HomeCard | null {
  const index = cards.findIndex((card) => card.id === current.id);
  const wrapped = index === -1 ? [...cards] : [...cards.slice(index + 1), ...cards.slice(0, index)];
  const eligible = wrapped.filter((card) => {
    if (card.kind === "zikr") return false;
    if (card.kind === "snippet" && card.slug === current.slug) return false;
    return !isTargetDone(card);
  });
  return eligible.find((card) => isDueNow(card, nowMs)) ?? eligible[0] ?? null;
}
