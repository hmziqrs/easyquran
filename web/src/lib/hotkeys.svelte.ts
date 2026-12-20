import { getHotkeyManager, type Hotkey, type HotkeyCallback, type HotkeyOptions } from "@tanstack/hotkeys";

export type { Hotkey, HotkeyCallback, HotkeyOptions };
export type HotkeyHandle = ReturnType<ReturnType<typeof getHotkeyManager>["register"]>;

export function registerHotkey(hotkey: Hotkey, callback: HotkeyCallback, options?: HotkeyOptions): HotkeyHandle {
  return getHotkeyManager().register(hotkey, callback, options);
}
