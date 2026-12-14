import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

import { buttonVariants } from "#lib/components/ui/button/button-variants.js";
import { cn, RAMP_TEXT_ROLES } from "#lib/utils.js";

// why: Vite rewrites new URL(..., import.meta.url), so vitest reads via process.cwd().
const read = (path: string): string => readFileSync(resolve(process.cwd(), path), "utf8");

const button = read("src/lib/components/ui/button/button-variants.ts");
const iconButton = read("src/lib/components/ui/icon-button/icon-button-variants.ts");
const iconButtonSvelte = read("src/lib/components/ui/icon-button/icon-button.svelte");
const input = read("src/lib/components/ui/input/input.svelte");
const textarea = read("src/lib/components/ui/textarea/textarea.svelte");
const label = read("src/lib/components/ui/label/label.svelte");
const tabsList = read("src/lib/components/ui/tabs/tabs-list.svelte");
const tabsTrigger = read("src/lib/components/ui/tabs/tabs-trigger.svelte");
const chip = read("src/lib/components/chip/Chip.svelte");
const metricCard = read("src/lib/components/card/MetricCard.svelte");

const PRIMITIVE_SOURCES = [
  ["button-variants.ts", button],
  ["icon-button-variants.ts", iconButton],
  ["icon-button.svelte", iconButtonSvelte],
  ["input.svelte", input],
  ["textarea.svelte", textarea],
  ["label.svelte", label],
  ["tabs-list.svelte", tabsList],
  ["tabs-trigger.svelte", tabsTrigger],
  ["Chip.svelte", chip],
  ["MetricCard.svelte", metricCard],
] as const;

describe("primitives §61 — semantic tokens only", () => {
  const paletteClass =
    /\b(?:bg|text|border|outline|fill|stroke)-(?:white|black|[a-z]+-\d{2,3})(?:\/\d+)?\b/;

  for (const [name, source] of PRIMITIVE_SOURCES) {
    it(`${name} contains no hard-coded palette color`, () => {
      expect(
        source.match(/#[0-9a-fA-F]{3,8}\b/),
        `${name} must not contain hex literals`,
      ).toBeNull();
      expect(source.match(paletteClass), `${name} must not use Tailwind palette colors`).toBeNull();
    });
  }
});

describe("button §35 + plan 03 state matrix", () => {
  it("primary pairs primary background with primary-foreground and a token hover", () => {
    expect(button).toContain("bg-primary text-primary-foreground");
    expect(button).toContain("hover:bg-primary-hover");
  });

  it("twMerge classifier keeps the on-fill text colour next to every ramp size role (vision r1 C3/C6)", () => {
    for (const role of RAMP_TEXT_ROLES) {
      const merged = cn("bg-primary text-primary-foreground", `min-h-11 px-6 text-${role}`);
      expect(merged, `role ${role} must not eat text-primary-foreground`).toContain(
        "text-primary-foreground",
      );
      expect(merged, `role ${role} must survive the merge itself`).toContain(`text-${role}`);
    }
  });

  it("buttonVariants output carries the on-fill colour at every sized variant (composed through tv's own merge)", () => {
    for (const size of ["sm", "md", "lg"] as const) {
      for (const variant of ["primary", "accent"] as const) {
        expect(buttonVariants({ variant, size })).toContain("text-primary-foreground");
      }
      expect(buttonVariants({ variant: "ink", size })).toContain("text-primary");
      expect(buttonVariants({ variant: "ink", size })).not.toContain("text-primary-foreground");
    }
  });

  it("ramp roles still conflict with explicit font sizes only, never with colours", () => {
    expect(cn("text-body-s", "text-[15px]")).toBe("text-[15px]");
    expect(cn("text-body-s", "text-primary")).toBe("text-body-s text-primary");
  });

  it("keeps the legacy accent CTA on the §35 primary role", () => {
    expect(button).toMatch(/\baccent:\s*"bg-primary text-primary-foreground/);
  });

  it("secondary stays transparent with border, ghost stays transparent until hover", () => {
    expect(button).toMatch(/\bsecondary:\s*"bg-transparent text-foreground border-border/);
    expect(button).toMatch(/\bghost:\s*"bg-transparent text-foreground hover:bg-surface-hover"/);
  });

  it("default size is a 44px target with control radius", () => {
    expect(button).toContain("min-h-11");
    expect(button).toContain("px-6");
    expect(button).toContain("rounded-control");
  });

  it("uses control radius — never raw md/lg", () => {
    expect(button).not.toContain("rounded-md");
    expect(button).not.toContain("rounded-lg");
  });

  it("focus uses the --focus-ring outline, not a removed indicator", () => {
    expect(button).toContain(
      "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
    );
  });

  it("state matrix: no active translate, disabled no-events + opacity, base owns focus-visible", () => {
    expect(button).not.toContain("active:translate-y-px");
    expect(button).toContain("disabled:pointer-events-none disabled:opacity-50");
  });

  it("every variant defines a hover state (focus-visible is owned by the base)", () => {
    const matches = [
      ...button.matchAll(
        /(?:^|\s)"?(?:primary|secondary|ghost|accent|quiet|ink|outline-ink)"?:\s*"([^"]+)"/g,
      ),
    ];
    expect(matches.length).toBe(7);
    for (const match of matches) {
      expect(match[1], `${match[1]} must contain a hover: state`).toContain("hover:");
    }
  });
});

describe("icon button §36/§51 + plan 03 geometry", () => {
  it("default is a 44px target", () => {
    expect(iconButton).toContain("size-11");
  });

  it("enforces the Lucide family sizing 18/20/24 with ~1.75 stroke", () => {
    expect(iconButton).toContain("[&_svg]:size-[18px]");
    expect(iconButton).toContain("[&_svg]:size-5");
    expect(iconButton).toContain("[&_svg]:size-6");
    expect(iconButton.match(/\[&_svg\]:stroke-\[1\.75\]/g)).toHaveLength(3);
  });

  it("uses control radius at every size", () => {
    const radii = iconButton.match(/rounded-(?:sm|md|lg|xl|pill|control)/g) ?? [];
    expect(radii.length).toBeGreaterThanOrEqual(3);
    expect([...new Set(radii)]).toEqual(["rounded-control"]);
  });

  it("state matrix: no active translate + per-variant hover, focus ring in base", () => {
    expect(iconButton).not.toContain("active:translate-y-px");
    expect(iconButton).toContain("focus-visible:outline-focus-ring");
    for (const match of iconButton.matchAll(/(?:ghost|secondary|primary):\s*\n?\s*"([^"]+)"/g)) {
      expect(match[1]).toContain("hover:");
    }
  });

  it("requires an accessible name rendered as aria-label", () => {
    expect(iconButtonSvelte).toContain("label: string;");
    expect(iconButtonSvelte).toContain("aria-label={label}");
  });
});

describe("inputs §37", () => {
  it("input is a control-radius field with focus-ring outline and offset", () => {
    expect(input).toContain("h-9");
    expect(input).toContain("border-border bg-background");
    expect(input).toContain("rounded-control");
    expect(input).toContain(
      "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
    );
    expect(input).not.toContain("ring-3");
  });

  it("textarea uses control radius and background ground, never a pill", () => {
    expect(textarea).toContain("border-border bg-background");
    expect(textarea).toContain("rounded-control");
    expect(textarea).not.toContain("rounded-pill");
    expect(textarea).toContain("outline-focus-ring");
  });

  it("label uses the §11 body-s typography role", () => {
    expect(label).toContain("text-body-s");
  });
});

describe("tabs §38", () => {
  it("list is a bordered control row", () => {
    expect(tabsList).toContain(
      "inline-flex h-9 items-center gap-1 rounded-control border border-border p-1",
    );
    expect(tabsList).not.toContain("border-b");
  });

  it("trigger uses control-inner radius with brand active tint, hover and focus ring", () => {
    expect(tabsTrigger).toContain("rounded-control-inner");
    expect(tabsTrigger).toContain("hover:bg-brand/5");
    expect(tabsTrigger).toContain("data-[state=active]:bg-brand/10");
    expect(tabsTrigger).toContain("data-[state=active]:text-brand-ink");
    expect(tabsTrigger).toContain("outline-focus-ring");
  });
});
