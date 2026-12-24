import { localeSettings } from "nsh";
import { EqPlatform } from "eq-native";

import { PlatformStore, tr } from "../../stores/app";
import { loadPrefs, prefs, updatePrefs } from "./prefs";
import { describeError } from "./shape";

export function deviceTimeZone(): string {
  return localeSettings().timeZone;
}

export async function scheduleDailyReminder(minute: number): Promise<boolean> {
  const zone = deviceTimeZone();
  const scheduled = await EqPlatform.scheduleDailyReminder(
    tr("settings_privacy_reminders", "Goal reminders"),
    tr("settings_privacy_reminders_intro", "One reminder a day, at your time."),
    minute,
    zone,
    null,
    null,
  );
  if (scheduled) updatePrefs({ reminderOn: true, reminderMinute: minute, reminderZone: zone });
  return scheduled;
}

export async function followDeviceTimeZone(): Promise<void> {
  try {
    await loadPrefs();
    const { reminderOn, reminderMinute, reminderZone } = prefs();
    if (!reminderOn || reminderZone === deviceTimeZone()) return;
    if (!(await scheduleDailyReminder(reminderMinute))) PlatformStore.breadcrumb("reminder kept its old time zone");
  } catch (error) {
    PlatformStore.breadcrumb(`reminder not rescheduled: ${describeError(error)}`);
  }
}
