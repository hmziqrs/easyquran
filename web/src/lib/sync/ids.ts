const COUNTER_MAX = 0xfff;
const COUNTER_START_LIMIT = 2048;
const TAIL_BYTES = 8;
const UUID_V7_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/iu;

// why: crypto.getRandomValues is missing on insecure origins, so Math.random is the fallback there.
function fillRandom(bytes: Uint8Array): void {
  if ("getRandomValues" in crypto) {
    crypto.getRandomValues(bytes);
    return;
  }
  for (let i = 0; i < bytes.length; i += 1) bytes[i] = Math.floor(Math.random() * 256);
}

function randomBytes(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  fillRandom(bytes);
  return bytes;
}

function hexOf(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export function encodeUuidV7(ms: number, counter: number, tail: Uint8Array): string {
  const time = Math.trunc(ms).toString(16).padStart(12, "0");
  const randA = counter.toString(16).padStart(3, "0");
  const variant = (((tail[0] ?? 0) & 0x3f) | 0x80).toString(16).padStart(2, "0");
  const rest = hexOf(tail.slice(1, TAIL_BYTES));
  return `${time.slice(0, 8)}-${time.slice(8)}-7${randA}-${variant}${rest.slice(0, 2)}-${rest.slice(2)}`;
}

export function isUuidV7(id: string): boolean {
  return UUID_V7_RE.test(id);
}

export interface UuidV7Source {
  readonly now: () => number;
  readonly random: (length: number) => Uint8Array;
}

function counterStart(bytes: Uint8Array): number {
  return (((bytes[0] ?? 0) << 8) | (bytes[1] ?? 0)) % COUNTER_START_LIMIT;
}

export function createUuidV7Generator(
  source: UuidV7Source = { now: () => Date.now(), random: randomBytes },
): () => string {
  let lastMs = -1;
  let counter = 0;
  return () => {
    const now = source.now();
    if (now > lastMs) {
      lastMs = now;
      counter = counterStart(source.random(2));
    } else if (counter >= COUNTER_MAX) {
      lastMs += 1;
      counter = counterStart(source.random(2));
    } else {
      counter += 1;
    }
    return encodeUuidV7(lastMs, counter, source.random(TAIL_BYTES));
  };
}

export const newEntityId: () => string = createUuidV7Generator();

export function uuidV7FromLegacy(legacyId: string, ms: number): string {
  const hex = legacyId.replaceAll("-", "").padEnd(32, "0");
  const tail = Uint8Array.from({ length: TAIL_BYTES }, (_, i) =>
    Number.parseInt(hex.slice(16 + i * 2, 18 + i * 2), 16),
  );
  const counter = Number.parseInt(hex.slice(13, 16), 16);
  return encodeUuidV7(Math.max(0, ms), counter, tail);
}

function sha1Round(i: number, b: number, c: number, d: number): { f: number; k: number } {
  if (i < 20) return { f: (b & c) | (~b & d), k: 0x5a827999 };
  if (i < 40) return { f: b ^ c ^ d, k: 0x6ed9eba1 };
  if (i < 60) return { f: (b & c) | (b & d) | (c & d), k: 0x8f1bbcdc };
  return { f: b ^ c ^ d, k: 0xca62c1d6 };
}

function sha1ExpandSchedule(dv: DataView, off: number, w: Uint32Array): void {
  for (let i = 0; i < 16; i += 1) w[i] = dv.getUint32(off + i * 4);
  for (let i = 16; i < 80; i += 1) {
    const v = (w[i - 3] ?? 0) ^ (w[i - 8] ?? 0) ^ (w[i - 14] ?? 0) ^ (w[i - 16] ?? 0);
    w[i] = (v << 1) | (v >>> 31);
  }
}

function sha1Compress(h: Uint32Array, w: Uint32Array): void {
  let a = h[0] ?? 0;
  let b = h[1] ?? 0;
  let c = h[2] ?? 0;
  let d = h[3] ?? 0;
  let e = h[4] ?? 0;
  for (let i = 0; i < 80; i += 1) {
    const { f, k } = sha1Round(i, b, c, d);
    const t = (((a << 5) | (a >>> 27)) + f + e + k + (w[i] ?? 0)) >>> 0;
    e = d;
    d = c;
    c = (b << 30) | (b >>> 2);
    b = a;
    a = t;
  }
  h[0] = ((h[0] ?? 0) + a) >>> 0;
  h[1] = ((h[1] ?? 0) + b) >>> 0;
  h[2] = ((h[2] ?? 0) + c) >>> 0;
  h[3] = ((h[3] ?? 0) + d) >>> 0;
  h[4] = ((h[4] ?? 0) + e) >>> 0;
}

// why: UUIDv5 namespacing needs SHA-1 synchronously, and crypto.subtle is async and missing on insecure origins.
function sha1(input: Uint8Array): Uint8Array {
  const h = new Uint32Array([0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0]);
  const padded = new Uint8Array((((input.length + 8) >>> 6) + 1) << 6);
  padded.set(input);
  padded[input.length] = 0x80;
  const dv = new DataView(padded.buffer);
  dv.setUint32(padded.length - 8, Math.floor(input.length / 0x20000000));
  dv.setUint32(padded.length - 4, input.length << 3);
  const w = new Uint32Array(80);
  for (let off = 0; off < padded.length; off += 64) {
    sha1ExpandSchedule(dv, off, w);
    sha1Compress(h, w);
  }
  const out = new Uint8Array(20);
  const odv = new DataView(out.buffer);
  for (let i = 0; i < 5; i += 1) odv.setUint32(i * 4, h[i] ?? 0);
  return out;
}

export function uuidV5(namespace: string, name: string): string {
  const hexNs = namespace.replaceAll("-", "");
  const ns = Uint8Array.from({ length: 16 }, (_, i) => Number.parseInt(hexNs.slice(i * 2, i * 2 + 2), 16));
  const nameBytes = new TextEncoder().encode(name);
  const input = new Uint8Array(ns.length + nameBytes.length);
  input.set(ns);
  input.set(nameBytes, ns.length);
  const bytes = sha1(input).slice(0, 16);
  bytes[6] = ((bytes[6] ?? 0) & 0x0f) | 0x50;
  bytes[8] = ((bytes[8] ?? 0) & 0x3f) | 0x80;
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}
