import type { Component } from "svelte";

let pending: Promise<Component> | null = null;

export function loadPalette(): Promise<Component> {
  pending ??= import("./GlobalSearchPalette.svelte").then((m) => m.default as Component);
  return pending;
}
