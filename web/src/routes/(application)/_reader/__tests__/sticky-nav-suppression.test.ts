import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";

describe("sticky nav programmatic-scroll suppression", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("is unsuppressed by default (marketing pages keep raw behavior)", () => {
    expect(stickyNav.scrollSuppressed).toBe(false);
  });

  it("suppresses while a programmatic window is open and briefly after", () => {
    const release = stickyNav.suppressProgrammaticScroll();
    expect(stickyNav.scrollSuppressed).toBe(true);
    release();
    expect(stickyNav.scrollSuppressed).toBe(true);
    vi.advanceTimersByTime(300);
    expect(stickyNav.scrollSuppressed).toBe(false);
  });

  it("stays suppressed until every nested window is released", () => {
    const releaseOuter = stickyNav.suppressProgrammaticScroll();
    const releaseInner = stickyNav.suppressProgrammaticScroll();
    releaseInner();
    expect(stickyNav.scrollSuppressed).toBe(true);
    releaseOuter();
    vi.advanceTimersByTime(300);
    expect(stickyNav.scrollSuppressed).toBe(false);
  });

  it("treats a release function as idempotent (no negative depth escape)", () => {
    const release = stickyNav.suppressProgrammaticScroll();
    release();
    release();
    vi.advanceTimersByTime(300);
    expect(stickyNav.scrollSuppressed).toBe(false);
  });

  it("does not touch the collapsed state", () => {
    stickyNav.collapse();
    const release = stickyNav.suppressProgrammaticScroll();
    release();
    vi.advanceTimersByTime(300);
    expect(stickyNav.collapsed).toBe(true);
    stickyNav.expand();
    expect(stickyNav.collapsed).toBe(false);
  });
});
