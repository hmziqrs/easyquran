export const HSTS = "max-age=63072000; includeSubDomains";
export const REFERRER_POLICY = "strict-origin-when-cross-origin";
export const PERMISSIONS_POLICY = "camera=(), microphone=(self), geolocation=()";

const TURNSTILE = "https://challenges.cloudflare.com";

const SCRIPT_ORIGINS = ["https://www.gstatic.com", "https://www.googletagmanager.com", TURNSTILE];

const CONNECT_ORIGINS = [
  "https://*.firebaseio.com",
  "wss://*.firebaseio.com",
  "https://firestore.googleapis.com",
  "https://firebase.googleapis.com",
  "https://firebaseinstallations.googleapis.com",
  "https://firebaseremoteconfig.googleapis.com",
  "https://firebaselogging.googleapis.com",
  "https://firebaselogging-pa.googleapis.com",
  "https://fcmregistrations.googleapis.com",
  "https://play.google.com",
  "https://www.google.com",
  "https://*.google-analytics.com",
  "https://*.analytics.google.com",
  "https://*.googletagmanager.com",
  TURNSTILE,
];

const DEV_CONNECT_ORIGINS = ["http://localhost:*", "ws://localhost:*", "wss://localhost:*"];

interface CspOptions {
  readonly scriptTokens?: readonly string[];
  readonly apiBase?: string;
  readonly dev?: boolean;
}

function apiOrigins(apiBase: string): string[] {
  const base = apiBase.replace(/\/+$/u, "");
  return base === "" ? [] : [`${base}/`];
}

export function buildCsp({ scriptTokens = [], apiBase = "", dev = false }: CspOptions = {}): string {
  const script = ["'self'", "'wasm-unsafe-eval'", ...scriptTokens, ...SCRIPT_ORIGINS];
  const connect = ["'self'", ...CONNECT_ORIGINS, ...apiOrigins(apiBase)];
  if (dev) {
    script.push("'unsafe-eval'");
    connect.push(...DEV_CONNECT_ORIGINS);
  }
  return [
    "default-src 'self'",
    `script-src ${script.join(" ")}`,
    `connect-src ${connect.join(" ")}`,
    "media-src 'self' blob: https://verses.quran.foundation https://mirrors.quranicaudio.com",
    "worker-src 'self' blob:",
    "img-src 'self' data: blob: https:",
    "style-src 'self' 'unsafe-inline'",
    `frame-src 'self' ${TURNSTILE}`,
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self'",
    "frame-ancestors 'none'",
  ].join("; ");
}
