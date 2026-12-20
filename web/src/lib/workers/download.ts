export interface DownloadSpec {
  url: string;
  sizeBytes: number;
  label?: string;
}

export interface Progress {
  loaded: number;
  total: number;
}

export type ProgressFn = (p: Progress) => void;

export const DOWNLOAD_BUDGET_MS = 120_000;

export function unsafeDownloadSpec(spec: { url: string; sizeBytes?: number; label?: string }): DownloadSpec {
  return spec as DownloadSpec;
}

export function verifyBytes<B extends Uint8Array<ArrayBuffer>>(buf: B, spec: DownloadSpec): Promise<B> {
  const name = spec.label ?? spec.url;
  if (spec.sizeBytes !== undefined && buf.byteLength !== spec.sizeBytes) {
    return Promise.reject(new Error(`${name}: size ${buf.byteLength} ≠ expected ${spec.sizeBytes}`));
  }
  return Promise.resolve(buf);
}

function assertWithinDeclaredSize(bytes: number, spec: DownloadSpec, controller: AbortController, kind: string): void {
  if (spec.sizeBytes !== undefined && spec.sizeBytes > 0 && bytes > spec.sizeBytes) {
    controller.abort();
    throw new Error(`${spec.label ?? spec.url}: ${kind} ${bytes} exceeds declared ${spec.sizeBytes} bytes`);
  }
}

async function readStreamBytes(
  body: ReadableStream<Uint8Array<ArrayBuffer>>,
  spec: DownloadSpec,
  controller: AbortController,
  onProgress?: ProgressFn,
): Promise<Uint8Array<ArrayBuffer>> {
  const total = spec.sizeBytes ?? 0;
  const reader = body.getReader();
  try {
    const chunks: Uint8Array[] = [];
    let loaded = 0;
    onProgress?.({ loaded: 0, total });
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!value) continue;
      assertWithinDeclaredSize(loaded + value.byteLength, spec, controller, "stream");
      chunks.push(value);
      loaded += value.byteLength;
      onProgress?.({ loaded, total });
    }
    const bytes = new Uint8Array(loaded);
    let off = 0;
    for (const chunk of chunks) {
      bytes.set(chunk, off);
      off += chunk.byteLength;
    }
    return bytes;
  } finally {
    await reader.cancel().catch(() => {});
  }
}

async function readBufferedBytes(
  res: Response,
  spec: DownloadSpec,
  controller: AbortController,
): Promise<Uint8Array<ArrayBuffer>> {
  const declared = res.headers ? res.headers.get("content-length") : null;
  if (declared !== null) {
    const cl = Number.parseInt(declared, 10);
    if (Number.isFinite(cl)) assertWithinDeclaredSize(cl, spec, controller, "Content-Length");
  }
  const buf = await res.arrayBuffer();
  assertWithinDeclaredSize(buf.byteLength, spec, controller, "body");
  return new Uint8Array(buf);
}

export async function downloadBytes(spec: DownloadSpec, onProgress?: ProgressFn): Promise<Uint8Array<ArrayBuffer>> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), DOWNLOAD_BUDGET_MS);
  try {
    const res = await fetch(spec.url, {
      headers: { "Accept-Encoding": "identity" },
      signal: controller.signal,
    });
    if (!res.ok) throw new Error(`fetch ${spec.label ?? spec.url}: HTTP ${res.status}`);

    const bytes = res.body
      ? await readStreamBytes(res.body, spec, controller, onProgress)
      : await readBufferedBytes(res, spec, controller);

    await verifyBytes(bytes, spec);
    return bytes;
  } finally {
    clearTimeout(timer);
  }
}
