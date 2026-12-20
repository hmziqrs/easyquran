const LATIN: ReadonlyMap<string, string> = new Map([
  ["\u0628", "b"],
  ["\u062A", "t"],
  ["\u062B", "th"],
  ["\u062C", "j"],
  ["\u062D", "ḥ"],
  ["\u062E", "kh"],
  ["\u062F", "d"],
  ["\u0630", "dh"],
  ["\u0631", "r"],
  ["\u0632", "z"],
  ["\u0633", "s"],
  ["\u0634", "sh"],
  ["\u0635", "ṣ"],
  ["\u0636", "ḍ"],
  ["\u0637", "ṭ"],
  ["\u0638", "ẓ"],
  ["\u0639", "ʿ"],
  ["\u063A", "gh"],
  ["\u0641", "f"],
  ["\u0642", "q"],
  ["\u0643", "k"],
  ["\u06A9", "k"],
  ["\u0644", "l"],
  ["\u0645", "m"],
  ["\u0646", "n"],
  ["\u0647", "h"],
  ["\u06BE", "h"],
  ["\u0648", "w"],
  ["\u064A", "y"],
  ["\u06CC", "y"],
]);

const SUN = new Set([
  "\u062A",
  "\u062B",
  "\u062F",
  "\u0630",
  "\u0631",
  "\u0632",
  "\u0633",
  "\u0634",
  "\u0635",
  "\u0636",
  "\u0637",
  "\u0638",
  "\u0644",
  "\u0646",
]);

const ALIF = "\u0627";
const WASLA = "\u0671";
const ALIF_MADDA = "\u0622";
const HAMZA = "\u0621";
const ALIF_HAMZA_ABOVE = "\u0623";
const ALIF_HAMZA_BELOW = "\u0625";
const WAW_HAMZA = "\u0624";
const YA_HAMZA = "\u0626";
const TA_MARBUTA = "\u0629";
const ALIF_MAQSURA = "\u0649";
const TATWEEL = "\u0640";
const SMALL_WAW = "\u06E5";
const SMALL_YA = "\u06E6";
const LAM = "\u0644";
const HA = "\u0647";
const WAW = "\u0648";
const YA = "\u064A";
const FARSI_YA = "\u06CC";

const FATHA = "\u064E";
const KASRA = "\u0650";
const DAMMA = "\u064F";
const FATHATAN = "\u064B";
const DAMMATAN = "\u064C";
const KASRATAN = "\u064D";
const OPEN_FATHATAN = "\u08F0";
const OPEN_DAMMATAN = "\u08F1";
const OPEN_KASRATAN = "\u08F2";
const SHADDA = "\u0651";
const SUKUN = "\u0652";
const SMALL_HIGH_SUKUN = "\u06E1";
const DAGGER_ALIF = "\u0670";
const MADDA = "\u0653";
const HAMZA_ABOVE = "\u0654";
const HAMZA_BELOW = "\u0655";
const SMALL_HIGH_YA = "\u06E7";
const ROUNDED_ZERO = "\u06DF";
const RECTANGULAR_ZERO = "\u06E0";

const HAMZA_DEFAULT_VOWEL: ReadonlyMap<string, string> = new Map([
  [HAMZA, ""],
  [ALIF_HAMZA_ABOVE, "a"],
  [ALIF_HAMZA_BELOW, "i"],
  [WAW_HAMZA, "u"],
  [YA_HAMZA, "i"],
]);

const VOWEL_MARKS: ReadonlyArray<readonly [string, string]> = [
  [FATHA, "a"],
  [KASRA, "i"],
  [DAMMA, "u"],
  [FATHATAN, "an"],
  [DAMMATAN, "un"],
  [KASRATAN, "in"],
  [OPEN_FATHATAN, "an"],
  [OPEN_DAMMATAN, "un"],
  [OPEN_KASRATAN, "in"],
];

const LONG: ReadonlyMap<string, string> = new Map([
  ["a", "ā"],
  ["i", "ī"],
  ["u", "ū"],
]);

const OTHER_BASES = new Set([ALIF, WASLA, ALIF_MADDA, TA_MARBUTA, ALIF_MAQSURA, TATWEEL, SMALL_WAW, SMALL_YA]);

interface Unit {
  readonly base: string;
  readonly marks: string;
}

function isMark(c: string): boolean {
  const cp = c.codePointAt(0) ?? 0;
  if (cp >= 0x064b && cp <= 0x065f) return true;
  if (cp === 0x0670) return true;
  if (cp >= 0x06d6 && cp <= 0x06dc) return true;
  if (cp >= 0x06df && cp <= 0x06e4) return true;
  if (cp >= 0x06e7 && cp <= 0x06e8) return true;
  if (cp >= 0x06ea && cp <= 0x06ed) return true;
  return cp >= 0x08d3 && cp <= 0x08ff;
}

function isBase(c: string): boolean {
  return LATIN.has(c) || HAMZA_DEFAULT_VOWEL.has(c) || OTHER_BASES.has(c);
}

function unitsOf(word: string): Unit[] {
  const units: { base: string; marks: string }[] = [];
  let open = false;
  for (const c of word) {
    if (isMark(c)) {
      const last = units.at(-1);
      if (open && last !== undefined) last.marks += c;
      continue;
    }
    open = isBase(c);
    if (open) units.push({ base: c, marks: "" });
  }
  return units;
}

function vowelOf(unit: Unit): string {
  if (unit.marks.includes(DAGGER_ALIF)) return "ā";
  for (const [mark, vowel] of VOWEL_MARKS) {
    if (unit.marks.includes(mark)) return vowel;
  }
  return "";
}

function isQuiet(unit: Unit): boolean {
  return unit.marks.includes(SUKUN) || unit.marks.includes(SMALL_HIGH_SUKUN);
}

function isBare(unit: Unit): boolean {
  return vowelOf(unit) === "" && !unit.marks.includes(SHADDA) && !isQuiet(unit);
}

function isAllahFrom(units: readonly Unit[], at: number): boolean {
  return (
    units.length === at + 3 && units[at]?.base === LAM && units[at + 1]?.base === LAM && units[at + 2]?.base === HA
  );
}

class Writer {
  out = "";
  capNext = false;

  push(s: string): void {
    if (s === "") return;
    if (!this.capNext) {
      this.out += s;
      return;
    }
    let next = "";
    for (const c of s) {
      const lead = this.capNext && c !== "ʿ" && c !== "ʾ";
      next += lead ? c.toUpperCase() : c;
      if (lead) this.capNext = false;
    }
    this.out += next;
  }

  lengthen(short: string): boolean {
    const last = this.out.at(-1);
    const long = LONG.get(short);
    if (last === undefined || long === undefined) return false;
    if (last.toLowerCase() !== short) return false;
    this.out = this.out.slice(0, -1) + (last === short ? long : long.toUpperCase());
    return true;
  }

  extend(short: string): void {
    if (!this.lengthen(short)) this.push(LONG.get(short) ?? short);
  }
}

function articleStart(units: readonly Unit[], w: Writer): number {
  const first = units[0];
  const lam = units[1];
  const next = units[2];
  if (first === undefined || lam === undefined || next === undefined) return 0;
  if (first.base !== ALIF && first.base !== WASLA) return 0;
  if (vowelOf(first) !== "" || lam.base !== LAM) return 0;
  if (lam.marks.includes(SHADDA)) {
    w.push("a");
    return 1;
  }
  if (vowelOf(lam) !== "") return 0;
  if (isAllahFrom(units, 1)) {
    w.push("A");
    return 1;
  }
  if (SUN.has(next.base) && !isQuiet(lam)) {
    w.push(`a${LATIN.get(next.base) ?? ""}-`);
    w.capNext = true;
    return 2;
  }
  w.push("al-");
  w.capNext = true;
  return 2;
}

function hamzaBase(unit: Unit): string {
  if (unit.base !== ALIF) return unit.base;
  if (unit.marks.includes(HAMZA_ABOVE)) return ALIF_HAMZA_ABOVE;
  if (unit.marks.includes(HAMZA_BELOW)) return ALIF_HAMZA_BELOW;
  return unit.base;
}

function emitAlif(unit: Unit, w: Writer): void {
  if (unit.base === ALIF_MADDA || unit.marks.includes(MADDA)) {
    if (w.lengthen("a")) return;
    w.push(w.out === "" ? "ā" : "ʾā");
    return;
  }
  const vowel = vowelOf(unit);
  if (vowel !== "") {
    w.push(vowel);
    return;
  }
  if (w.out === "") {
    w.push("a");
    return;
  }
  w.lengthen("a");
}

function emitHamza(base: string, unit: Unit, w: Writer): void {
  let vowel = vowelOf(unit);
  if (vowel === "" && !isQuiet(unit)) vowel = HAMZA_DEFAULT_VOWEL.get(base) ?? "";
  w.push(w.out === "" ? vowel : `ʾ${vowel}`);
}

function emitConsonant(latin: string, unit: Unit, single: boolean, w: Writer): void {
  const doubled = unit.marks.includes(SHADDA) && !single;
  w.push((doubled ? latin + latin : latin) + vowelOf(unit));
}

function emitGlide(unit: Unit, short: string, consonant: string, w: Writer): void {
  if (isBare(unit) && w.lengthen(short)) return;
  emitConsonant(consonant, unit, false, w);
}

function emitMaqsura(unit: Unit, w: Writer): void {
  const vowel = vowelOf(unit);
  if (vowel !== "" && vowel !== "ā") {
    w.push(`y${vowel}`);
    return;
  }
  if (w.lengthen("a") || w.lengthen("i")) return;
  w.push("ā");
}

function emitLam(units: readonly Unit[], at: number, single: boolean, w: Writer): void {
  const unit = units[at];
  if (unit === undefined) return;
  const next = units[at + 1];
  if (w.out !== "" && isBare(unit) && next?.marks.includes(SHADDA) === true) return;
  const allahTail = units[at - 1]?.base === LAM && next?.base === HA && at + 2 === units.length;
  const vowel = vowelOf(unit);
  if (allahTail && (vowel === "a" || vowel === "")) {
    const doubled = unit.marks.includes(SHADDA) && !single;
    w.push(doubled ? "llā" : "lā");
    return;
  }
  emitConsonant("l", unit, single, w);
}

function emitMarkUnit(base: string, unit: Unit, w: Writer): boolean {
  if (base === ALIF || base === ALIF_MADDA) {
    emitAlif(unit, w);
    return true;
  }
  if (base === WASLA) {
    if (w.out === "") w.push("i");
    return true;
  }
  if (base === TATWEEL) {
    if (unit.marks.includes(DAGGER_ALIF)) w.extend("a");
    if (unit.marks.includes(SMALL_HIGH_YA)) w.extend("i");
    return true;
  }
  if (base === SMALL_WAW) {
    w.extend("u");
    return true;
  }
  if (base === SMALL_YA) {
    w.extend("i");
    return true;
  }
  return false;
}

function emitLetterUnit(
  base: string,
  unit: Unit,
  ctx: { units: readonly Unit[]; at: number; single: boolean; w: Writer },
): boolean {
  if (base === TA_MARBUTA) {
    const vowel = vowelOf(unit);
    ctx.w.push(vowel === "" ? "h" : `t${vowel}`);
    return true;
  }
  if (base === ALIF_MAQSURA) {
    emitMaqsura(unit, ctx.w);
    return true;
  }
  if (base === WAW) {
    emitGlide(unit, "u", "w", ctx.w);
    return true;
  }
  if (base === YA || base === FARSI_YA) {
    emitGlide(unit, "i", "y", ctx.w);
    return true;
  }
  if (base === LAM) {
    emitLam(ctx.units, ctx.at, ctx.single, ctx.w);
    return true;
  }
  return false;
}

function emitUnit(units: readonly Unit[], at: number, single: boolean, w: Writer): void {
  const unit = units[at];
  if (unit === undefined) return;
  if (unit.marks.includes(ROUNDED_ZERO) || unit.marks.includes(RECTANGULAR_ZERO)) return;
  const base = hamzaBase(unit);
  if (emitMarkUnit(base, unit, w)) return;
  if (emitLetterUnit(base, unit, { units, at, single, w })) return;
  if (HAMZA_DEFAULT_VOWEL.has(base)) {
    emitHamza(base, unit, w);
    return;
  }
  emitConsonant(LATIN.get(base) ?? "", unit, single, w);
  if (unit.marks.includes(SMALL_HIGH_YA)) w.extend("i");
}

export function transliterate(word: string): string {
  const units = unitsOf(word);
  const w = new Writer();
  const start = articleStart(units, w);
  for (let at = start; at < units.length; at += 1) {
    emitUnit(units, at, at === 2 && start === 2, w);
  }
  return w.out;
}
