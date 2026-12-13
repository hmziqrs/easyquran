import { platform } from "nsh";
import { EqPlatform } from "eq-native";

export type OAuthProvider = "google" | "apple" | "facebook" | "github" | "discord";

export const PROVIDER_ORDER: readonly OAuthProvider[] = ["google", "apple", "facebook", "github", "discord"];

const PROVIDER_NAMES: Record<OAuthProvider, string> = {
  google: "Google",
  apple: "Apple",
  facebook: "Facebook",
  github: "GitHub",
  discord: "Discord",
};

export type SignInHandler = () => Promise<void>;

export interface SignInHandlers {
  oauth?: (provider: OAuthProvider) => Promise<void>;
  passkey?: SignInHandler;
}

let handlers: SignInHandlers = {};

export function setSignInHandlers(next: SignInHandlers): void {
  handlers = { ...handlers, ...next };
}

export function signInHandlers(): SignInHandlers {
  return handlers;
}

function googleClientEnv(): string {
  if (platform.os === "ios") return "EQ_GOOGLE_IOS_CLIENT_ID";
  if (platform.os === "android") return "EQ_GOOGLE_ANDROID_CLIENT_ID";
  return "EQ_GOOGLE_DESKTOP_CLIENT_ID";
}

function clientEnv(provider: OAuthProvider): string {
  const names: Record<OAuthProvider, string> = {
    google: googleClientEnv(),
    apple: "EQ_APPLE_SERVICES_ID",
    facebook: "EQ_FACEBOOK_APP_ID",
    github: "EQ_GITHUB_CLIENT_ID",
    discord: "EQ_DISCORD_CLIENT_ID",
  };
  return names[provider];
}

function configured(provider: OAuthProvider): boolean {
  const value = EqPlatform.env(clientEnv(provider));
  return value !== null && value.trim() !== "";
}

export function providerName(provider: OAuthProvider): string {
  return PROVIDER_NAMES[provider];
}

export function oauthProviders(): OAuthProvider[] {
  if (handlers.oauth === undefined) return [];
  const social = PROVIDER_ORDER.filter(configured);
  // why: iOS review requires Sign in with Apple beside any other social sign-in, so without it none show.
  if (platform.os === "ios" && social.length > 0 && !social.includes("apple")) return [];
  return social;
}

export async function passkeysAvailable(): Promise<boolean> {
  if (handlers.passkey === undefined) return false;
  try {
    return await EqPlatform.passkeysAvailable();
  } catch {
    return false;
  }
}
