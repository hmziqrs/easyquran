import { clamp } from "es-toolkit";

export const SURAH_PAGE_WINDOW_SIZE = 7;
export const SURAH_PAGE_WINDOW_MAX = 15;

export function virtualPageWindow(
  pages: readonly number[],
  focus: number,
  size = SURAH_PAGE_WINDOW_SIZE,
): readonly number[] {
  if (pages.length <= size) return pages;
  const focusIndex = pages.reduce(
    (closest, page, index) => (Math.abs(page - focus) < Math.abs((pages[closest] ?? 0) - focus) ? index : closest),
    0,
  );
  const before = Math.floor(size / 2);
  const start = clamp(focusIndex - before, 0, pages.length - size);
  return pages.slice(start, start + size);
}

export function windowSizeForViewport(
  viewportHeight: number,
  focusPageHeight: number,
  min = SURAH_PAGE_WINDOW_SIZE,
  max = SURAH_PAGE_WINDOW_MAX,
): number {
  if (viewportHeight <= 0 || !Number.isFinite(focusPageHeight) || focusPageHeight <= 0) return min;
  const perSide = Math.ceil((viewportHeight * 1.5) / focusPageHeight);
  return clamp(perSide * 2 + 1, min, max);
}
