import { describe, expect, it } from "vitest";

const sources = import.meta.glob<string>(
  [
    "../../../hooks.server.ts",
    "../../../../server.ts",
    "../../../../vite-plugin-preview-headers.ts",
    "../../../../static/_headers",
  ],
  { query: "?raw", import: "default", eager: true },
);

describe("web-tier Permissions-Policy", () => {
  it("finds every web-tier header source", () => {
    expect(Object.keys(sources)).toHaveLength(4);
  });

  it.each(Object.entries(sources))("%s opens microphone to self only", (_path, text) => {
    expect(text).toContain("microphone=(self)");
    expect(text).not.toContain("microphone=()");
    expect(text).not.toMatch(/microphone=\*/u);
    expect(text).toContain("camera=()");
    expect(text).toContain("geolocation=()");
  });
});
