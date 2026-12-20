import { groupBy } from "es-toolkit";

import { SNIPPETS, SNIPPET_KIND_ORDER, type Snippet, type SnippetKind } from "#lib/data/snippets.js";

export const prerender = true;

const BY_KIND = groupBy(SNIPPETS, (snippet: Snippet) => snippet.kind);

function snippetGroups(): { kind: SnippetKind; snippets: Snippet[] }[] {
  return SNIPPET_KIND_ORDER.map((kind) => ({ kind, snippets: BY_KIND[kind] ?? [] }));
}

export const load = () => ({
  groups: snippetGroups(),
});
