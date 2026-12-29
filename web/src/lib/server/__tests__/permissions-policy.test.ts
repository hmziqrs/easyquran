import { describe, expect, it } from "vitest";

import { scriptHashTokens } from "#lib/server/preview-headers.js";
import { buildCsp, HSTS, PERMISSIONS_POLICY } from "#lib/server/security-headers.js";
import appHtml from "#src/app.html?raw";
import staticHeaders from "#root/static/_headers?raw";

const servers = import.meta.glob<string>(["/src/hooks.server.ts", "/server.ts", "/vite-plugin-preview-headers.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});

describe("web-tier Permissions-Policy", () => {
  it("opens microphone to self only", () => {
    expect(PERMISSIONS_POLICY).toBe("camera=(), microphone=(self), geolocation=()");
  });

  it("finds every server that sends it", () => {
    expect(Object.keys(servers)).toHaveLength(3);
  });

  it.each(Object.entries(servers))("%s sends the shared policy", (_path, text) => {
    expect(text).toContain("PERMISSIONS_POLICY");
    expect(text).not.toContain("microphone=");
  });
});

describe("static _headers", () => {
  it("repeats the shared headers with the hash of the inline theme script", () => {
    const scriptTokens = scriptHashTokens(appHtml);
    expect(scriptTokens).toHaveLength(1);
    expect(staticHeaders).toContain(`Content-Security-Policy: ${buildCsp({ scriptTokens })}\n`);
    expect(staticHeaders).toContain(`Permissions-Policy: ${PERMISSIONS_POLICY}\n`);
    expect(staticHeaders).toContain(`Strict-Transport-Security: ${HSTS}\n`);
  });
});

describe("buildCsp", () => {
  it("lets Turnstile load on every page, prerendered or not", () => {
    const csp = buildCsp();
    for (const directive of ["script-src", "connect-src", "frame-src"]) {
      expect(csp).toMatch(new RegExp(`${directive} [^;]*https://challenges\\.cloudflare\\.com`, "u"));
    }
  });
});
