import type { JSX } from "nsh";

import { tr } from "../../stores/app";
import { Intro, LinkRow, Section, SettingsPage, SwitchRow } from "./kit";
import { analyticsLocked, analyticsOn, setAnalytics } from "./prefs";

export function PrivacySettings(): JSX.Element {
  return (
    <SettingsPage testID="settings-privacy">
      <Intro text={tr("settings_privacy_intro", "Analytics, notifications and updates.")} />
      <Section note={tr("legal_privacy_summary", "")}>
        <SwitchRow
          title={tr("reader_analytics", "Analytics")}
          on={analyticsOn()}
          disabled={analyticsLocked()}
          testID="privacy-analytics"
          onChange={setAnalytics}
        />
      </Section>
      <Section note={tr("settings_privacy_sync_note", "Preferences are stored on this device.")}>
        <LinkRow title={tr("footer_privacy", "Privacy Policy")} to="/privacy" />
      </Section>
    </SettingsPage>
  );
}
