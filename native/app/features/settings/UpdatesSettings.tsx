import type { JSX } from "nsh";
import { openUrl, signal } from "nsh";
import { checkForUpdate, downloadUpdate, installAndRestart, shellInfo, type AppUpdate } from "nsh/updater";

import { PlatformStore, tr } from "../../stores/app";
import { ActionButton, Intro, Section, SettingsPage, StatusLine, ValueRow } from "./kit";
import { describeError } from "./shape";

type UpdateState = "idle" | "checking" | "current" | "available" | "failed" | "installing";

const state = signal<UpdateState>("idle");
const found = signal<AppUpdate | null>(null);

function installedVersion(): string {
  const info = shellInfo();
  const version = info.version ?? "";
  if (info.build === null || info.build === undefined) return version;
  return `${version} (${info.build})`;
}

function statusText(): string {
  const labels: Record<UpdateState, string> = {
    idle: tr("native_settings_app_not_checked", "Not checked yet"),
    checking: tr("settings_app_status_checking", "Checking…"),
    current: tr("settings_app_status_up_to_date", "Up to date"),
    available: tr("settings_app_status_update_ready", "Update ready"),
    failed: tr("native_settings_app_check_failed", "Couldn't check for updates."),
    installing: tr("settings_app_status_checking", "Checking…"),
  };
  return labels[state()];
}

async function check(): Promise<void> {
  state.set("checking");
  try {
    const update = await checkForUpdate();
    found.set(update);
    state.set(update === null ? "current" : "available");
  } catch (error) {
    PlatformStore.breadcrumb(`update check failed: ${describeError(error)}`);
    state.set("failed");
  }
}

async function apply(): Promise<void> {
  const update = found();
  if (update === null) return;
  if (!update.canInstall) {
    await openUrl(update.url);
    return;
  }
  state.set("installing");
  try {
    await downloadUpdate();
    await installAndRestart();
  } catch (error) {
    PlatformStore.report(error);
    state.set("failed");
  }
}

export function UpdatesSettings(): JSX.Element {
  return (
    <SettingsPage testID="settings-updates">
      <Intro text={tr("settings_app_intro", "Installation state and updates for the app on this device.")} />
      <Section>
        <ValueRow title={tr("settings_app_installed", "Installed version")} value={installedVersion()} testID="updates-installed" />
        <If when={found()}>
          {(update) => <ValueRow title={tr("settings_app_latest", "Latest version")} value={update().version} />}
        </If>
      </Section>
      <StatusLine text={statusText()} tone={state() === "failed" ? "error" : "muted"} testID="updates-status" />
      <ActionButton
        title={tr("settings_app_check_updates", "Check for updates")}
        busyTitle={tr("settings_app_status_checking", "Checking…")}
        busy={state() === "checking" || state() === "installing"}
        variant="outline"
        testID="updates-check"
        onPress={() => void check()}
      />
      <If when={state() === "available"}>
        <ActionButton
          title={tr("settings_app_reload_update", "Reload to update")}
          testID="updates-apply"
          onPress={() => void apply()}
        />
      </If>
    </SettingsPage>
  );
}
