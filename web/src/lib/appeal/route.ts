export const APPEAL_PATH = "/appeal";

export const APPEAL_TOKEN_PATTERN = /^[0-9a-f]{64}$/u;

export const APPEAL_HEADERS = {
  "X-Robots-Tag": "noindex",
  "Referrer-Policy": "no-referrer",
} as const;

export function isAppealPath(pathname: string): boolean {
  return pathname === APPEAL_PATH || pathname.startsWith(`${APPEAL_PATH}/`);
}

export function appealTokenFromInput(input: string): string | null {
  const trimmed = input.trim();
  const candidate = trimmed.includes("/appeal/")
    ? trimmed.slice(trimmed.lastIndexOf("/appeal/") + "/appeal/".length)
    : trimmed;
  const token = candidate.replace(/[/?#].*$/u, "");
  return APPEAL_TOKEN_PATTERN.test(token) ? token : null;
}
