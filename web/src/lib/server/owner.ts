import { OWNER_SOURCE_URL } from "$app/env/private";

import { SITE } from "#lib/config/site.js";
import { fetchWithTimeout } from "#lib/quran/fetch.js";
import type { OwnerPublic } from "#lib/types/owner.js";

const DEFAULT_SOURCE_URL = "https://hmziq.rs/me.json";
const OWNER_URL = OWNER_SOURCE_URL || DEFAULT_SOURCE_URL;
const FETCH_TIMEOUT_MS = 5_000;
const CACHE_TTL_MS = 60 * 60 * 1000;

export interface OwnerProfile {
  username: string;
  name: string;
  title: string;
  tagline: string;
  yearsOfExperience: number;
  email: string;
  websites: { alternative: string; portfolio: string; cv: string };
  social: { github: string; linkedin: string; twitter: string; instagram: string };
}

const FALLBACK_PROFILE: OwnerProfile = {
  username: "hmziqrs",
  name: "hmziqrs",
  title: "",
  tagline: "",
  yearsOfExperience: 0,
  email: SITE.contactEmail,
  websites: { alternative: "", portfolio: "https://hmziq.rs", cv: "" },
  social: { github: "hmziqrs", linkedin: "hmziqrs", twitter: "hmziqrs", instagram: "hmziqrs" },
};

let cached: { profile: OwnerProfile; expires: number } | null = null;
let inflight: Promise<OwnerProfile> | null = null;

function isOwnerProfile(d: unknown): d is Pick<OwnerProfile, "email" | "social"> {
  if (!d) return false;
  const candidate = d as OwnerProfile;
  return typeof candidate.email === "string" && typeof candidate.social?.twitter === "string";
}

export function fetchOwnerProfile(opts?: { force?: boolean }): Promise<OwnerProfile> {
  if (!opts?.force && cached && cached.expires > Date.now()) return Promise.resolve(cached.profile);

  if (!inflight || opts?.force) {
    inflight = (async () => {
      try {
        const res = await fetchWithTimeout(OWNER_URL, { timeout: FETCH_TIMEOUT_MS });
        if (!res.ok) throw new Error(`owner fetch HTTP ${res.status}`);
        const data: unknown = await res.json();
        if (!isOwnerProfile(data)) throw new Error("owner payload shape invalid");
        const partial = data as Partial<OwnerProfile>;
        const profile: OwnerProfile = {
          ...FALLBACK_PROFILE,
          ...partial,
          websites: { ...FALLBACK_PROFILE.websites, ...partial.websites },
          social: { ...FALLBACK_PROFILE.social, ...partial.social },
        };
        cached = { profile, expires: Date.now() + CACHE_TTL_MS };
        return cached.profile;
      } catch {
        cached = { profile: FALLBACK_PROFILE, expires: Date.now() + CACHE_TTL_MS };
        return FALLBACK_PROFILE;
      } finally {
        inflight = null;
      }
    })();
  }
  return inflight;
}

export async function getOwnerPublic(): Promise<OwnerPublic> {
  const p = await fetchOwnerProfile();
  return {
    email: SITE.contactEmail,
    x: `https://x.com/${p.social.twitter}`,
    xHandle: `@${p.social.twitter}`,
  };
}

export function getOwnerProfile(): Promise<OwnerProfile> {
  return fetchOwnerProfile();
}
