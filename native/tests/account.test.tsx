import { expect, open, test, describe } from "nsh/test";

import {
  appealTokenFromInput,
  confirmRule,
  dateOfBirthRule,
  emailCodeRule,
  emailRule,
  isPastDate,
  passwordRule,
  sixDigitRule,
} from "../app/features/auth/rules";
import { classifyAuthError } from "../app/features/auth/errors";
import { decodePrefs } from "../app/features/settings/prefs";

const ENTRY = "../app/features/settings/accountPreview.tsx";
const TOKEN = "a".repeat(64);

function at(path: string) {
  return open(ENTRY, { host: { params: { path } } });
}

describe("auth rules", () => {
  test("email and password bounds match the server", () => {
    expect(emailRule("")).toBe("Enter your email address.");
    expect(emailRule("nope")).toBeDefined();
    expect(emailRule(" you@example.com ")).toBeUndefined();
    expect(passwordRule("short")).toBe("Password must be at least 12 characters.");
    expect(passwordRule("x".repeat(12))).toBeUndefined();
    expect(passwordRule("x".repeat(257))).toBe("Password must be 256 characters or fewer.");
  });

  test("confirm waits for a valid password before reporting a mismatch", () => {
    expect(confirmRule("short", "other")).toBeUndefined();
    expect(confirmRule("x".repeat(12), "y".repeat(12))).toBe("Passwords do not match.");
    expect(confirmRule("x".repeat(12), "")).toBe("Re-enter your password to confirm it.");
  });

  test("codes and dates", () => {
    expect(sixDigitRule("12345a")).toBe("The code is 6 digits.");
    expect(sixDigitRule(" 123456 ")).toBeUndefined();
    expect(emailCodeRule("ABCDEFGH")).toBeUndefined();
    expect(emailCodeRule("ABC")).toBe("The code is 8 characters.");
    expect(isPastDate("2000-02-29")).toBe(true);
    expect(isPastDate("2001-02-29")).toBe(false);
    expect(isPastDate("2999-01-01")).toBe(false);
    expect(dateOfBirthRule("")).toBe("Enter your date of birth.");
  });

  test("appeal tokens come only from a bare token or an appeal link", () => {
    expect(appealTokenFromInput(TOKEN)).toBe(TOKEN);
    expect(appealTokenFromInput(`https://easyquran.fyi/appeal/${TOKEN}?x=1`)).toBe(TOKEN);
    expect(appealTokenFromInput("https://evil.example/" + TOKEN.slice(1))).toBeNull();
    expect(appealTokenFromInput(TOKEN.toUpperCase())).toBeNull();
  });

  test("api errors map to the right copy", () => {
    expect(classifyAuthError(new Error("network: offline")).kind).toBe("network");
    expect(classifyAuthError("http 429: rate_limited").kind).toBe("rateLimit");
    expect(classifyAuthError("http 401: invalid_credentials").kind).toBe("credentials");
    expect(classifyAuthError("http 400: invalid_totp").kind).toBe("totp");
    expect(classifyAuthError("http 400: pending_login_expired").kind).toBe("expired");
    expect(classifyAuthError("http 500: -").kind).toBe("generic");
  });

  test("stored prefs reject out-of-range values", () => {
    const prefs = decodePrefs(JSON.stringify({ palette: "ink", mode: "dark", arabicSize: 999, translationFont: "comic" }));
    expect(prefs.palette).toBe("ink");
    expect(prefs.mode).toBe("dark");
    expect(prefs.arabicSize).toBe(30);
    expect(prefs.translationFont).toBe("sans");
    expect(decodePrefs("{not json").palette).toBe("default");
  });
});

describe("account screens", () => {
  test("settings hub opens appearance and saves a palette", async () => {
    const app = await at("/settings");
    expect(app.shows("id:settings-hub")).toBe(true);
    await app.press("id:settings-nav-appearance");
    await app.waitFor("id:settings-appearance");
    await app.press("id:palette-ink");
    await app.waitUntil(() => (app.storage()["easyquran.native.settings"] ?? "").includes('"palette":"ink"'));
  });

  test("an account font this phone lacks is left alone until another is picked", async () => {
    const app = await open(ENTRY, {
      platform: "android",
      host: { params: { path: "/settings/reading" } },
      storage: { "easyquran.native.settings": JSON.stringify({ arabicFont: "amiri", arabicSize: 40 }) },
    });
    const saved = (): string => app.storage()["easyquran.native.settings"] ?? "";
    await app.waitFor("text:40");
    await app.press("id:reading-arabic-font");
    await app.waitFor("text:KFGQPC Uthman Taha Naskh v1");
    expect(app.shows("text:Amiri")).toBe(false);
    expect(saved()).toContain('"arabicFont":"amiri"');
    await app.press("text:KFGQPC Uthman Taha Naskh v1");
    await app.waitUntil(() => saved().includes('"arabicFont":"taha_v1"'));
  });

  test("login validates before calling the api", async () => {
    const app = await at("/login");
    await app.press("id:login-submit");
    await app.waitFor("text:Enter your email address.");
    await app.type("id:login-email", "not-an-email");
    await app.waitFor("text:Enter a valid email address, like you@example.com.");
    expect(app.requests()).toHaveLength(0);
  });

  test("appeal entry rejects a foreign link", async () => {
    const app = await at("/appeal");
    await app.type("id:appeal-entry", "https://evil.example/x");
    await app.press("id:appeal-entry-submit");
    await app.waitFor("text:That does not look like an appeal link. Check the email and try again.");
  });

  test("legal and unknown routes", async () => {
    const terms = await at("/terms");
    expect(terms.shows("id:legal-terms")).toBe(true);
    const missing = await at("/definitely-not-a-route");
    expect(missing.shows("id:not-found")).toBe(true);
  });
});
