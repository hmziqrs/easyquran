import counts from "./footnotes.json";

export function hasFootnotes(id: string): boolean {
  return Object.hasOwn(counts, id);
}
