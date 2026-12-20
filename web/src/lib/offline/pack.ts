export interface Pack {
  entries: Record<string, number>;
  bodies: string[];
}

function fail(msg: string): never {
  throw new Error(`[offline] ${msg}`);
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function validateBodies(rawBodies: unknown): string[] {
  if (!Array.isArray(rawBodies)) fail("pack bodies is not an array");
  for (let i = 0; i < rawBodies.length; i++) {
    if (typeof rawBodies[i] !== "string") fail(`pack body ${i} is not a string`);
  }
  return rawBodies as string[];
}

function validateEntries(rawEntries: unknown, bodyCount: number): Record<string, number> {
  if (!isPlainObject(rawEntries)) fail("pack entries is not an object");
  const entries = Object.entries(rawEntries);
  for (const [key, value] of entries) {
    if (typeof value !== "number" || !Number.isInteger(value) || value < 0 || value >= bodyCount) {
      fail(`pack entry "${key}" has invalid index`);
    }
  }
  if (entries.length !== bodyCount) {
    fail(`pack entries/bodies length mismatch: ${entries.length} != ${bodyCount}`);
  }
  return rawEntries as Record<string, number>;
}

export function decodePack(text: string): Pack {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    fail("pack is not valid JSON");
  }
  if (!isPlainObject(parsed)) fail("pack root is not an object");
  if (parsed.version !== 1) fail(`pack version unsupported: ${String(parsed.version)}`);
  const bodies = validateBodies(parsed.bodies);
  const entries = validateEntries(parsed.entries, bodies.length);
  return { entries, bodies };
}
