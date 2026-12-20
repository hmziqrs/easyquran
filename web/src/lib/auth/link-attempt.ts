import { browser } from "$app/env";

import { isIdentityProvider, type IdentityProvider } from "#lib/auth/account-client.js";

const KEY = "eq:link-provider";

export function rememberLinkProvider(provider: IdentityProvider): void {
  if (!browser) return;
  try {
    sessionStorage.setItem(KEY, provider);
  } catch {}
}

export function consumeLinkProvider(): IdentityProvider | null {
  if (!browser) return null;
  let raw: string | null = null;
  try {
    raw = sessionStorage.getItem(KEY);
    sessionStorage.removeItem(KEY);
  } catch {
    return null;
  }
  if (raw === null || !isIdentityProvider(raw)) return null;
  return raw;
}
