import type { JSX } from "nsh";

import { AudioStore, AuthStore, tr } from "../../stores/app";
import { activeMode, activePalette } from "../../theme";
import { LinkRow, Section, SettingsPage } from "./kit";
import { asRecord, str } from "./shape";

export const SETTINGS_ROUTES = {
  appearance: "/settings/appearance",
  reading: "/settings/reading",
  audio: "/settings/audio",
  notifications: "/settings/notifications",
  privacy: "/settings/privacy",
  account: "/settings/account",
  sessions: "/settings/account/sessions",
  devices: "/settings/account/devices",
  updates: "/settings/updates",
} as const;

export function paletteLabel(id: string): string {
  if (id === "default") return "Theme Default";
  return tr(`settings_palette_${id}_label`, id);
}

export function modeLabel(mode: string): string {
  return tr(`theme_${mode}`, mode);
}

function accountValue(): string {
  if (!AuthStore.signedIn()) return tr("settings_account_sign_in", "Sign in");
  const user = asRecord(AuthStore.user());
  return str(user, "name") ?? str(user, "email") ?? "";
}

export function SettingsHub(): JSX.Element {
  return (
    <SettingsPage testID="settings-hub">
      <Section>
        <LinkRow
          title={tr("settings_section_account", "Account")}
          value={accountValue()}
          to={SETTINGS_ROUTES.account}
          last
          testID="settings-nav-account"
        />
      </Section>
      <Section>
        <LinkRow
          title={tr("settings_section_appearance", "Appearance")}
          value={`${paletteLabel(activePalette())} · ${modeLabel(activeMode())}`}
          to={SETTINGS_ROUTES.appearance}
          testID="settings-nav-appearance"
        />
        <LinkRow
          title={tr("settings_section_reading", "Reading")}
          to={SETTINGS_ROUTES.reading}
          testID="settings-nav-reading"
        />
        <If when={AudioStore.enabled()}>
          <LinkRow
            title={tr("native_settings_audio", "Audio")}
            to={SETTINGS_ROUTES.audio}
            testID="settings-nav-audio"
          />
        </If>
        <LinkRow
          title={tr("reader_notifications", "Notifications")}
          to={SETTINGS_ROUTES.notifications}
          testID="settings-nav-notifications"
        />
        <LinkRow
          title={tr("settings_section_privacy", "Privacy")}
          to={SETTINGS_ROUTES.privacy}
          testID="settings-nav-privacy"
        />
        <LinkRow
          title={tr("settings_section_app", "App")}
          to={SETTINGS_ROUTES.updates}
          last
          testID="settings-nav-updates"
        />
      </Section>
      <Section title={tr("footer_company_heading", "Project")}>
        <LinkRow title={tr("footer_about", "About")} to="/about" testID="settings-nav-about" />
        <LinkRow title={tr("footer_faq", "FAQ")} to="/faq" testID="settings-nav-faq" />
        <LinkRow title={tr("footer_contact", "Contact")} to="/contact" last testID="settings-nav-contact" />
      </Section>
      <Section title={tr("footer_legal_heading", "Legal")}>
        <LinkRow title={tr("footer_privacy", "Privacy Policy")} to="/privacy" testID="settings-nav-privacy-policy" />
        <LinkRow title={tr("footer_terms", "Terms of Service")} to="/terms" last testID="settings-nav-terms" />
      </Section>
    </SettingsPage>
  );
}
