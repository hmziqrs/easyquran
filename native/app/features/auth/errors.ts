import { tr } from "../../stores/app";
import { describeError } from "../settings/shape";
import { trArgs } from "../settings/text";

export type AuthErrorKind = "network" | "rateLimit" | "credentials" | "expired" | "totp" | "mismatch" | "generic";

const HTTP = /^http (\d{3}): (.*)$/u;
const RETRY_AFTER = /(\d+)\s*s/u;

export interface ClassifiedError {
  kind: AuthErrorKind;
  status: number | null;
  code: string;
}

export function classifyAuthError(error: unknown): ClassifiedError {
  const message = describeError(error).trim();
  if (message.startsWith("network")) return { kind: "network", status: null, code: "" };
  const match = HTTP.exec(message);
  if (match === null) return { kind: "generic", status: null, code: message };
  const status = Number(match[1]);
  const code = (match[2] ?? "").toLowerCase();
  if (status === 429) return { kind: "rateLimit", status, code };
  if (code.includes("totp") || code.includes("two_fa")) return { kind: "totp", status, code };
  if (code.includes("expired") || status === 410) return { kind: "expired", status, code };
  if (code.includes("mismatch")) return { kind: "mismatch", status, code };
  if (status === 401 || code.includes("credential")) return { kind: "credentials", status, code };
  return { kind: "generic", status, code };
}

function rateLimitMessage(code: string): string {
  const seconds = RETRY_AFTER.exec(code);
  if (seconds === null) return tr("auth_rate_limit", "Too many attempts. Please wait a moment and try again.");
  return trArgs("auth_rate_limit_seconds", "Too many attempts. Please try again in {seconds}s.", { seconds: seconds[1] ?? "" });
}

export function authErrorMessage(error: unknown, expiredKey = "auth_sign_in_expired"): string {
  const classified = classifyAuthError(error);
  const messages: Record<AuthErrorKind, () => string> = {
    network: () => tr("auth_network_error", "Network error. Check your connection and try again."),
    rateLimit: () => rateLimitMessage(classified.code),
    credentials: () => tr("auth_credential_failure", "Email or password is incorrect."),
    expired: () => tr(expiredKey, "Your session expired. Please start again."),
    totp: () => tr("auth_invalid_totp", "Invalid authentication code."),
    mismatch: () => tr("auth_confirm_mismatch_server", "Password and confirm password do not match"),
    generic: () => tr("auth_generic_try_again", "Something went wrong. Please try again."),
  };
  return messages[classified.kind]();
}
