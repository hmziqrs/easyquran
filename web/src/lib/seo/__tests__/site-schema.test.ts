import { describe, expect, it, vi } from "vitest";

vi.mock("$app/env", () => ({ dev: false }));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: undefined,
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

import { SITE } from "#lib/config/site.js";
import { siteJsonLdGraph } from "#lib/seo/site-schema.js";

describe("siteJsonLdGraph", () => {
  const graph = siteJsonLdGraph();
  const [website, organization] = graph["@graph"];

  it("includes both WebSite and Organization nodes", () => {
    expect(website["@type"]).toBe("WebSite");
    expect(organization["@type"]).toBe("Organization");
  });

  it("gives both nodes a non-empty name and description", () => {
    for (const node of [website, organization]) {
      expect(node.name.length).toBeGreaterThan(0);
      expect(node.description.length).toBeGreaterThan(0);
    }
  });

  it("exposes a customer support contact point with a contact url and no email to scrape", () => {
    const contact = organization.contactPoint[0];
    expect(contact?.["@type"]).toBe("ContactPoint");
    expect(contact?.contactType).toBe("customer support");
    expect(contact?.email).toBeUndefined();
    expect(contact?.url.endsWith("/contact")).toBe(true);
  });

  it("links the organization to at least two profiles", () => {
    expect(organization.sameAs.length).toBeGreaterThanOrEqual(2);
  });

  it("keeps the website url, publisher reference and logo url", () => {
    expect(website.url).toBe(SITE.url);
    expect(website.publisher["@id"]).toBe(`${SITE.url}/#organization`);
    expect(organization.logo.url.length).toBeGreaterThan(0);
  });

  it("serializes without undefined values on required keys", () => {
    const parsed: unknown = JSON.parse(JSON.stringify(graph));
    expect(parsed).toBeTypeOf("object");
    for (const key of [
      "@context",
      "@graph[0].name",
      "@graph[0].description",
      "@graph[0].publisher",
      "@graph[1].name",
      "@graph[1].description",
      "@graph[1].contactPoint",
    ]) {
      expect(parsed).toHaveProperty(key);
    }
  });

  it("publishes a contact email on SITE", () => {
    expect(SITE.contactEmail).toContain("@");
  });
});
