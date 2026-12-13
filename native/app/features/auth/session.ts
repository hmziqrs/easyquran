import { EqPlatform } from "eq-native";

import { popRoute, openRoute, replaceRoute } from "../../shell/router";
import { AuthStore, PlatformStore } from "../../stores/app";
import { asRecord, flag } from "../settings/shape";

export const AUTH_ROUTES = {
  login: "/login",
  register: "/register",
  verifyEmail: "/verify-email",
  forgotPassword: "/forgot-password",
  totp: "/totp",
  appeal: "/appeal",
} as const;

export type AuthPhaseName = "unknown" | "signedOut" | "pendingTotp" | "unverified" | "signedIn" | "banned";

export interface BanInfo {
  reasonCode: string | null;
  appealPath: string | null;
}

export function phaseName(): AuthPhaseName {
  const phase = asRecord(AuthStore.phase());
  const name = phase?.phase;
  if (typeof name !== "string") return "unknown";
  const known: readonly AuthPhaseName[] = ["unknown", "signedOut", "pendingTotp", "unverified", "signedIn", "banned"];
  const found = known.find((entry) => entry === name);
  return found ?? "unknown";
}

export function banInfo(): BanInfo | null {
  const phase = asRecord(AuthStore.phase());
  if (phase?.phase !== "banned") return null;
  const reason = phase.reasonCode;
  const appeal = phase.appealPath;
  return {
    reasonCode: typeof reason === "string" ? reason : null,
    appealPath: typeof appeal === "string" ? appeal : null,
  };
}

export function appealRoute(path: string | null): string | null {
  if (path === null) return null;
  if (path === AUTH_ROUTES.appeal || path.startsWith(`${AUTH_ROUTES.appeal}/`)) return path;
  return null;
}

export function afterSignIn(user: unknown): void {
  const profile = asRecord(user);
  try {
    EqPlatform.setMinorAccount(flag(profile, "isMinor"));
  } catch (error) {
    PlatformStore.report(error);
  }
  if (!flag(profile, "isVerified")) {
    replaceRoute(AUTH_ROUTES.verifyEmail);
    return;
  }
  if (popRoute()) return;
  openRoute("/");
}
