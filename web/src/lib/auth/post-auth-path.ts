import type { UserProfile } from "#lib/auth/auth-client.js";

export function postAuthPath(user: UserProfile | null, returnTarget?: string | null): string {
  if (user && !user.is_verified) return "/verify-email";
  return returnTarget && returnTarget.length > 0 ? returnTarget : "/surah";
}
