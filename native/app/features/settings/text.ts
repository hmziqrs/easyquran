import { EqI18n } from "eq-native";

import { I18nStore } from "../../stores/app";

export function trArgs(key: string, fallback: string, args: Record<string, string | number>): string {
  if (EqI18n.has(key)) return EqI18n.tArgs(I18nStore.locale(), key, args);
  let out = fallback;
  for (const [name, value] of Object.entries(args)) out = out.replaceAll(`{${name}}`, String(value));
  return out;
}
