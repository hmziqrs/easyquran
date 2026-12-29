import { OpenerKind, type OpenerKind as OpenerKindValue } from "#lib/data/quran-types.js";

export function canonicalOpenerKind(surah: number): OpenerKindValue {
  if (surah === 1) return OpenerKind.Verse;
  if (surah === 9) return OpenerKind.None;
  return OpenerKind.Header;
}
