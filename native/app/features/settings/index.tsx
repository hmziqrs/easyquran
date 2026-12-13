import type { JSX } from "nsh";

import { registerScreen, screenTitle, type ScreenContext, type ScreenEntry } from "../../shell/screenRegistry";
import { tr } from "../../stores/app";
import { AppealScreen } from "../auth/AppealScreen";
import { ForgotPasswordScreen } from "../auth/ForgotPasswordScreen";
import { LoginScreen } from "../auth/LoginScreen";
import { RegisterScreen } from "../auth/RegisterScreen";
import { AUTH_ROUTES } from "../auth/session";
import { TotpScreen } from "../auth/TotpScreen";
import { VerifyEmailScreen } from "../auth/VerifyEmailScreen";
import {
  AboutScreen,
  ContactScreen,
  FaqScreen,
  MARKETING_ROUTES,
  NotFoundScreen,
  PrivacyPolicyScreen,
  TermsScreen,
} from "../marketing/MarketingScreens";
import { AccountSettings } from "./AccountSettings";
import { DevicesScreen, SessionsScreen } from "./AccountLists";
import { AppearanceSettings } from "./AppearanceSettings";
import { AudioSettings } from "./AudioSettings";
import { NotificationSettings } from "./NotificationSettings";
import { loadPrefs } from "./prefs";
import { PrivacySettings } from "./PrivacySettings";
import { ReadingSettings } from "./ReadingSettings";
import { SETTINGS_ROUTES, SettingsHub } from "./SettingsHub";
import { UpdatesSettings } from "./UpdatesSettings";

export { loadPrefs, prefs, updatePrefs, type SettingsPrefs } from "./prefs";
export { setSignInHandlers, type SignInHandlers } from "../auth/providers";
export { AUTH_ROUTES } from "../auth/session";
export { MARKETING_ROUTES } from "../marketing/MarketingScreens";
export { SETTINGS_ROUTES } from "./SettingsHub";

function exact(path: string): (ctx: ScreenContext) => boolean {
  return (ctx) => ctx.path === path;
}

function prefixed(path: string): (ctx: ScreenContext) => boolean {
  return (ctx) => ctx.path === path || ctx.path.startsWith(`${path}/`);
}

function screen(
  id: string,
  match: (ctx: ScreenContext) => boolean,
  key: string,
  fallback: string,
  render: (ctx: ScreenContext) => JSX.Element,
): ScreenEntry {
  return { id, match, title: () => tr(key, fallback), render };
}

let probing = false;

function unmatched(ctx: ScreenContext): boolean {
  if (probing) return false;
  probing = true;
  try {
    // why: registerScreen puts later entries first, so a plain catch-all would shadow screens registered before it; this one matches only when the registry would fall back.
    return screenTitle(ctx.path) === tr("native_route_not_found", "Not found");
  } finally {
    probing = false;
  }
}

export const ACCOUNT_SCREENS: readonly ScreenEntry[] = [
  screen("not-found", unmatched, "native_route_not_found", "Not found", (ctx) => <NotFoundScreen path={ctx.path} />),
  screen("settings", exact("/settings"), "nav_settings", "Settings", () => <SettingsHub />),
  screen("settings-appearance", exact(SETTINGS_ROUTES.appearance), "settings_section_appearance", "Appearance", () => (
    <AppearanceSettings />
  )),
  screen("settings-reading", exact(SETTINGS_ROUTES.reading), "settings_section_reading", "Reading", () => <ReadingSettings />),
  screen("settings-audio", exact(SETTINGS_ROUTES.audio), "native_settings_audio", "Audio", () => <AudioSettings />),
  screen("settings-notifications", exact(SETTINGS_ROUTES.notifications), "reader_notifications", "Notifications", () => (
    <NotificationSettings />
  )),
  screen("settings-privacy", exact(SETTINGS_ROUTES.privacy), "settings_section_privacy", "Privacy", () => <PrivacySettings />),
  screen("settings-account", exact(SETTINGS_ROUTES.account), "settings_section_account", "Account", () => <AccountSettings />),
  screen("settings-sessions", exact(SETTINGS_ROUTES.sessions), "native_account_sessions", "Sessions", () => <SessionsScreen />),
  screen("settings-devices", exact(SETTINGS_ROUTES.devices), "account_devices_heading", "Devices", () => <DevicesScreen />),
  screen("settings-updates", exact(SETTINGS_ROUTES.updates), "settings_section_app", "App", () => <UpdatesSettings />),
  screen("auth-login", exact(AUTH_ROUTES.login), "native_route_log_in", "Log in", () => <LoginScreen />),
  screen("auth-register", exact(AUTH_ROUTES.register), "auth_create_account", "Create account", () => <RegisterScreen />),
  screen("auth-verify-email", exact(AUTH_ROUTES.verifyEmail), "native_route_verify_email", "Verify email", () => (
    <VerifyEmailScreen />
  )),
  screen("auth-forgot-password", exact(AUTH_ROUTES.forgotPassword), "native_route_forgot_password", "Forgot password", () => (
    <ForgotPasswordScreen />
  )),
  screen("auth-totp", exact(AUTH_ROUTES.totp), "auth_totp_heading", "Two-factor code", () => <TotpScreen />),
  screen("auth-appeal", prefixed(AUTH_ROUTES.appeal), "native_route_appeal", "Appeal", (ctx) => <AppealScreen path={ctx.path} />),
  screen("marketing-about", exact(MARKETING_ROUTES.about), "footer_about", "About", () => <AboutScreen />),
  screen("marketing-faq", exact(MARKETING_ROUTES.faq), "footer_faq", "FAQ", () => <FaqScreen />),
  screen("marketing-contact", exact(MARKETING_ROUTES.contact), "footer_contact", "Contact", () => <ContactScreen />),
  screen("legal-privacy", exact(MARKETING_ROUTES.privacy), "native_route_privacy", "Privacy", () => <PrivacyPolicyScreen />),
  screen("legal-terms", exact(MARKETING_ROUTES.terms), "native_route_terms", "Terms", () => <TermsScreen />),
];

let unregister: (() => void)[] = [];

export function registerAccountScreens(): () => void {
  for (const dispose of unregister) dispose();
  unregister = ACCOUNT_SCREENS.map((entry) => registerScreen(entry));
  void loadPrefs();
  return () => {
    for (const dispose of unregister) dispose();
    unregister = [];
  };
}
