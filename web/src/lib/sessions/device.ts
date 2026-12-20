import type { DeviceKind } from "./schema";

export function deviceKind(): DeviceKind {
  if (!("navigator" in globalThis)) return "desktop";
  const ua = navigator.userAgent;
  if (/iPad|Tablet|PlayBook|Silk/iu.test(ua)) return "tablet";
  if (/Android/iu.test(ua)) return /Mobile/iu.test(ua) ? "phone" : "tablet";
  if (/iPhone|iPod|Mobile|Windows Phone/iu.test(ua)) return "phone";
  if (/Macintosh/iu.test(ua) && navigator.maxTouchPoints > 1) return "tablet";
  return "desktop";
}
