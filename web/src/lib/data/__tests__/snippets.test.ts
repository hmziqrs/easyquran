import { sortBy } from "es-toolkit";
import { describe, expect, it } from "vitest";

import { SNIPPETS } from "#lib/data/snippets.js";

describe("snippet references", () => {
  it("run in mushaf order, because a passage completes at its last reference", () => {
    for (const snippet of SNIPPETS) {
      expect(snippet.refs, snippet.slug).toEqual(sortBy(snippet.refs, ["surah", "ayahStart"]));
    }
  });
});
