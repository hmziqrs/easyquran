import type { JSX } from "nsh";
import { localeSettings, signal } from "nsh";
import { Push } from "nsh-extra";
import { Permissions, PermissionsError, type Status } from "nsh-permissions";
import { EqPlatform } from "eq-native";

import { AuthStore, PlatformStore, tr } from "../../stores/app";
import { ChoiceRow, Intro, Section, SettingsPage, StatusLine, SwitchRow } from "./kit";
import { prefs, updatePrefs } from "./prefs";
import { describeError } from "./shape";
import { trArgs } from "./text";

type PushStatus = "idle" | "busy" | "blocked" | "error" | "unavailable";

const pushStatus = signal<PushStatus>("idle");
const permissions = new Permissions();

const BLOCKED: ReadonlySet<Status> = new Set<Status>(["denied", "permanentlyDenied", "restricted"]);
const reminderError = signal<string | null>(null);

const REMINDER_HOURS: readonly number[] = Array.from({ length: 24 }, (_, hour) => hour);

function hourLabel(hour: number): string {
  return `${String(hour).padStart(2, "0")}:00`;
}

function pushNote(): string {
  const status = pushStatus();
  if (!EqPlatform.pushConfigured() || status === "unavailable") {
    return tr("reader_notifications_unavailable", "Notifications unavailable (not configured).");
  }
  const notes: Record<PushStatus, string> = {
    idle: "",
    busy: tr("reader_notifications_checking", "Checking…"),
    blocked: tr("reader_notifications_blocked", "Blocked in your settings."),
    error: tr("reader_notifications_error", "Couldn't turn on notifications. Try again."),
    unavailable: "",
  };
  if (status !== "idle") return notes[status];
  if (prefs().pushOn) return tr("reader_notifications_on", "On — you'll receive notifications.");
  return tr("reader_notifications_off_updates", "Off — enable to get updates.");
}

async function enablePush(): Promise<void> {
  pushStatus.set("busy");
  try {
    const status = await permissions.request("notifications");
    if (BLOCKED.has(status)) {
      pushStatus.set("blocked");
      return;
    }
    // why: register() stays pending offline, so the toggle must not wait on the token.
    Push.register().catch((error: unknown) => PlatformStore.breadcrumb(`push register: ${describeError(error)}`));
    updatePrefs({ pushOn: true });
    pushStatus.set("idle");
  } catch (error) {
    if (error instanceof PermissionsError && error.code === "ERR_PERMISSIONS_UNSUPPORTED_PLATFORM") {
      pushStatus.set("unavailable");
      return;
    }
    PlatformStore.report(error);
    pushStatus.set("error");
  }
}

function disablePush(): void {
  EqPlatform.deletePushToken(Push.token() !== null);
  updatePrefs({ pushOn: false });
  pushStatus.set("idle");
}

function timeZone(): string {
  return localeSettings().timeZone;
}

async function scheduleReminder(minute: number): Promise<void> {
  reminderError.set(null);
  try {
    const scheduled = await EqPlatform.scheduleDailyReminder(
      tr("settings_privacy_reminders", "Goal reminders"),
      tr("settings_privacy_reminders_intro", "One reminder a day, at your time."),
      minute,
      timeZone(),
      null,
      null,
    );
    if (!scheduled) {
      reminderError.set(tr("settings_privacy_reminders_needs_push", "Turn on notifications first, then try again."));
      updatePrefs({ reminderOn: false });
      return;
    }
    updatePrefs({ reminderOn: true, reminderMinute: minute });
  } catch (error) {
    PlatformStore.report(error);
    reminderError.set(tr("settings_privacy_reminders_error", "Could not save the reminder. Try again."));
  }
}

function setReminder(on: boolean): void {
  if (!on) {
    EqPlatform.cancelDailyReminder();
    updatePrefs({ reminderOn: false });
    return;
  }
  void scheduleReminder(prefs().reminderMinute);
}

function setReminderHour(index: number): void {
  const hour = REMINDER_HOURS[index] ?? 20;
  const minute = hour * 60;
  if (!prefs().reminderOn) {
    updatePrefs({ reminderMinute: minute });
    return;
  }
  void scheduleReminder(minute);
}

export function NotificationSettings(): JSX.Element {
  return (
    <SettingsPage testID="settings-notifications">
      <Section title={tr("reader_notifications", "Notifications")} note={pushNote()}>
        <SwitchRow
          title={tr("reader_notifications", "Notifications")}
          on={prefs().pushOn}
          disabled={!EqPlatform.pushConfigured() || pushStatus() === "busy"}
          testID="notifications-push"
          onChange={(on) => {
            if (on) {
              void enablePush();
              return;
            }
            disablePush();
          }}
        />
      </Section>
      <Section title={tr("settings_privacy_reminders", "Goal reminders")}>
        <SwitchRow
          title={tr("settings_privacy_reminders", "Goal reminders")}
          note={tr("settings_privacy_reminders_intro", "One reminder a day, at your time.")}
          on={prefs().reminderOn}
          disabled={!AuthStore.signedIn() && !prefs().reminderOn}
          testID="notifications-reminder"
          onChange={setReminder}
        />
        <ChoiceRow
          title={tr("settings_privacy_reminders_time", "Time")}
          items={REMINDER_HOURS.map(hourLabel)}
          selected={Math.floor(prefs().reminderMinute / 60)}
          testID="notifications-reminder-time"
          onSelect={setReminderHour}
        />
      </Section>
      <If when={!AuthStore.signedIn()}>
        <Intro text={tr("settings_privacy_reminders_signed_out", "Sign in to set a goal reminder.")} />
      </If>
      <Intro text={trArgs("settings_privacy_reminders_zone", "Times follow {zone}.", { zone: timeZone() })} />
      <StatusLine text={reminderError()} tone="error" testID="notifications-reminder-error" />
    </SettingsPage>
  );
}
