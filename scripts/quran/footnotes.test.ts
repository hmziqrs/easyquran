import assert from "node:assert/strict";
import test from "node:test";

import { qulPageText } from "./footnotes-mirrors.ts";
import { plainText, quranEncNotes } from "./footnotes-text.ts";

test("QuranEnc notes split on their markers, inline or not, keeping cross references", () => {
  assert.deepEqual(quranEncNotes("a[3] b[4]", "[3] see [4] below\n[4]- second [3]"), [
    { marker: "3", text: "see [4] below" },
    { marker: "4", text: "second [3]" },
  ]);
  assert.deepEqual(quranEncNotes("a[1401]", "[1401]- four digits"), [
    { marker: "1401", text: "four digits" },
  ]);
  assert.deepEqual(quranEncNotes("a[١] b[٢]", "[1]　one [2]　two"), [
    { marker: "1", text: "one" },
    { marker: "2", text: "two" },
  ]);
});

test("notes for verses without bracket markers keep the source's number, else none", () => {
  assert.deepEqual(quranEncNotes("a(1) b(2)", "1 Bayuda. 2 Baklisto."), [
    { marker: "1", text: "Bayuda." },
    { marker: "2", text: "Baklisto." },
  ]);
  assert.deepEqual(quranEncNotes("a1", "1. see verse 35.\n2. a list item"), [
    { marker: "1", text: "see verse 35.\n2. a list item" },
  ]);
  assert.deepEqual(quranEncNotes("a", "99 names are meant."), [
    { marker: "", text: "99 names are meant." },
  ]);
});

test("a QUL page is only accepted for the exact note id it was asked for", () => {
  const page =
    '<div id=title>\n 7\n</div>\n<div id="body">\n<div class="p-6 x">\n<div>\n</div>\n<div>\n a &amp; b\n</div>\n</div>\n</div>';
  assert.equal(qulPageText("7", page), "a & b");
  assert.throws(() => qulPageText("8", page));
});

test("note text loses markup and entities but keeps quoted angle brackets", () => {
  assert.equal(plainText("<p>a &amp; <b>b</b></p><p>&#x631; &lt;c&gt; <ነ></p>"), "a & b\nر <c> <ነ>");
});
