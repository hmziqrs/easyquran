export type JsonValue = null | boolean | number | string | JsonValue[] | { [key: string]: JsonValue };

export type JsonRecord = Record<string, JsonValue>;

export type BooleanRecord = Record<string, boolean>;
export type StringRecord = Record<string, string>;
export type NumberRecord = Record<string, number>;

export function asObject(raw: unknown): JsonRecord | undefined {
  if (raw && typeof raw === "object" && !Array.isArray(raw)) {
    return raw as JsonRecord;
  }
  return undefined;
}

export function asNumber(raw: unknown, min: number, max: number): number | undefined {
  return typeof raw === "number" && Number.isFinite(raw) && raw >= min && raw <= max ? raw : undefined;
}

export function asString(raw: unknown): string | undefined {
  return typeof raw === "string" ? raw : undefined;
}

export function asLiteral<T extends string>(raw: unknown, options: readonly T[]): T | undefined {
  if (typeof raw === "string" && options.some((option) => option === raw)) {
    return raw as T;
  }
  return undefined;
}

export function asNullableObject(raw: unknown): "null" | "object" | undefined {
  if (raw === null) return "null";
  if (raw && typeof raw === "object" && !Array.isArray(raw)) return "object";
  return undefined;
}

export function asBooleanRecord(raw: unknown) {
  const obj = asObject(raw);
  const out: BooleanRecord = {};
  if (obj) {
    for (const [k, v] of Object.entries(obj)) {
      if (v === true) out[k] = true;
    }
  }
  return out;
}

export function asStringRecord(raw: unknown) {
  const obj = asObject(raw);
  const out: StringRecord = {};
  if (obj) {
    for (const [k, v] of Object.entries(obj)) {
      if (typeof v === "string") out[k] = v;
    }
  }
  return out;
}

export function asNumberRecord(raw: unknown, min: number, max: number) {
  const obj = asObject(raw);
  const out: NumberRecord = {};
  if (obj) {
    for (const [k, v] of Object.entries(obj)) {
      const n = asNumber(v, min, max);
      if (n !== undefined && Number.isSafeInteger(n)) out[k] = n;
    }
  }
  return out;
}

export function asArray<T>(raw: unknown, decodeItem: (item: unknown) => T | undefined): T[] {
  if (!Array.isArray(raw)) return [];
  const out: T[] = [];
  for (const item of raw) {
    const decoded = decodeItem(item);
    if (decoded !== undefined) out.push(decoded);
  }
  return out;
}
