export type AuthFooterLinkId = "privacy" | "terms" | "contact" | "faq";

const LINKS_BY_PATH = {
  "/login": ["privacy", "terms"],
  "/register": ["privacy", "terms"],
  "/forgot-password": ["contact", "faq"],
  "/verify-email": ["contact", "faq"],
} satisfies Record<string, readonly AuthFooterLinkId[]>;

const TITLES_BY_PATH = {
  "/login": "Sign in · EasyQuran",
  "/register": "Create account · EasyQuran",
  "/forgot-password": "Reset your password · EasyQuran",
  "/verify-email": "Verify your email · EasyQuran",
} satisfies Record<string, string>;

function normalize(pathname: string): string {
  return pathname.replace(/\/+$/u, "") || "/";
}

export function authFooterLinkIds(pathname: string): readonly AuthFooterLinkId[] {
  const normalized = normalize(pathname);
  for (const [path, ids] of Object.entries(LINKS_BY_PATH)) {
    if (path === normalized) return ids;
  }
  return [];
}

export function authPageTitle(pathname: string): string | null {
  const normalized = normalize(pathname);
  for (const [path, title] of Object.entries(TITLES_BY_PATH)) {
    if (path === normalized) return title;
  }
  return null;
}
