export type Json = Record<string, unknown>;

export function asRecord(value: unknown): Json | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  return value as Json;
}

export function asList(value: unknown): Json[] {
  if (!Array.isArray(value)) return [];
  const out: Json[] = [];
  for (const entry of value) {
    const item = asRecord(entry);
    if (item !== null) out.push(item);
  }
  return out;
}

export function str(source: Json | null, key: string): string | null {
  const value = source?.[key];
  if (typeof value === "string" && value !== "") return value;
  if (typeof value === "number") return String(value);
  return null;
}

export function num(source: Json | null, key: string): number | null {
  const value = source?.[key];
  if (typeof value === "number" && Number.isFinite(value)) return value;
  return null;
}

export function flag(source: Json | null, key: string): boolean {
  return source?.[key] === true;
}

export function describeError(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}
