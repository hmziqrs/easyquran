export const HUE_SOFT = {
  1: "var(--hue-1-soft)",
  2: "var(--hue-2-soft)",
  3: "var(--hue-3-soft)",
  4: "var(--hue-4-soft)",
  5: "var(--hue-5-soft)",
  6: "var(--hue-6-soft)",
  7: "var(--hue-7-soft)",
  8: "var(--hue-8-soft)",
} as const;

export type HueSlot = keyof typeof HUE_SOFT;
