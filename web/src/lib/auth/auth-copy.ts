import type { AuthErrorEnvelope } from "#lib/auth/auth-client.js";
import {
  auth_account_deletion_pending,
  auth_account_exists_resend,
  auth_already_signed_in_reset,
  auth_credential_failure,
  auth_generic_try_again,
  auth_network_error,
  auth_passkey_unavailable,
  auth_rate_limit,
  auth_rate_limit_seconds,
  auth_reset_code_sent,
  auth_reset_success,
  auth_totp_subheading,
  auth_verify_email_next,
} from "#lib/i18n/m/auth.js";

export const credentialFailureMessage = (): string => auth_credential_failure();
export const resetCodeSent = (): string => auth_reset_code_sent();
export const alreadySignedInReset = (): string => auth_already_signed_in_reset();
export const accountExistsResend = (): string => auth_account_exists_resend();
export const verifyEmailNext = (): string => auth_verify_email_next();
export const twoFaNext = (): string => auth_totp_subheading();
export const resetSuccess = (): string => auth_reset_success();
export const genericTryAgain = (): string => auth_generic_try_again();
export const networkError = (): string => auth_network_error();
export const rateLimit = (): string => auth_rate_limit();
export const passkeyUnavailable = (): string => auth_passkey_unavailable();

export type ErrorKind = "field" | "credential" | "banned" | "verified-only" | "rate-limit" | "transport" | "server";

export const BANNED_TYPE = "AUTH_006";
export const DELETION_PENDING_REASON = "account_deletion_pending";

export interface BanNotice {
  readonly reasonCode: string | null;
  readonly appealPath: string | null;
}

export interface ClassifiedError {
  readonly kind: ErrorKind;
  readonly fieldErrors: Readonly<Record<string, string>>;
  readonly message: string;
  readonly banNotice?: BanNotice;
}

const REASON_CODE_PATTERN = /^[a-z][a-z0-9_-]{0,39}$/;
const APPEAL_PATH_MAX = 200;

function isSafeAppealPath(path: string): boolean {
  return path.length <= APPEAL_PATH_MAX && path.startsWith("/") && !path.startsWith("//");
}

interface BanContextWire {
  readonly reasonCode?: unknown;
  readonly appealPath?: unknown;
}

export function readBanNotice(error: AuthErrorEnvelope | null): BanNotice {
  const context = error?.context;
  if (!context || typeof context !== "object") return { reasonCode: null, appealPath: null };
  const wire = context as BanContextWire;
  const code = wire.reasonCode;
  const appeal = wire.appealPath;
  return {
    reasonCode: typeof code === "string" && REASON_CODE_PATTERN.test(code) ? code : null,
    appealPath: typeof appeal === "string" && isSafeAppealPath(appeal) ? appeal : null,
  };
}

interface ErrorContextNode {
  readonly message?: unknown;
  readonly errors?: unknown;
}
type FieldErrorContextValue = string | (string | ErrorContextNode)[] | ErrorContextNode;
type FieldErrorContext = Readonly<Record<string, FieldErrorContextValue>>;
type FieldErrors = Record<string, string>;

function readNodeMessage(entry: string | ErrorContextNode): string | null {
  if (typeof entry === "string" && entry.trim()) return entry;
  if (!entry || typeof entry !== "object") return null;
  const msg = entry.message;
  return typeof msg === "string" && msg.trim() ? msg : null;
}

function pickFieldMessage(value: FieldErrorContextValue | undefined): string | null {
  if (typeof value === "string" && value.trim()) return value;
  if (Array.isArray(value)) {
    for (const entry of value) {
      const found = readNodeMessage(entry);
      if (found) return found;
    }
    return null;
  }
  if (value && typeof value === "object") return readNodeMessage(value);
  return null;
}

export function extractFieldErrors(error: AuthErrorEnvelope | null, fields: ReadonlyArray<string>) {
  const out: FieldErrors = {};
  if (!error?.context) return out;
  const root = error.context as FieldErrorContext;
  const bucket = (root.errors && typeof root.errors === "object" ? root.errors : root) as FieldErrorContext;
  for (const field of fields) {
    const msg = pickFieldMessage(bucket[field]);
    if (msg) out[field] = msg;
  }
  return out;
}

const CREDENTIAL_STATUSES = new Set([401, 403, 404]);
const CREDENTIAL_TYPES = new Set(["AUTH_001", "AUTH_002", "AUTH_003", "AUTH_004", "AUTH_009"]);
const RATE_LIMIT_TYPES = new Set(["AUTH_007", "SRV_004"]);
export const VERIFIED_ONLY_TYPES = new Set(["AUTH_008", "AUTH_VERIFICATION_REQUIRED"]);

export function isVerifiedOnlyError(error: AuthErrorEnvelope | null): boolean {
  if (!error?.type) return false;
  return VERIFIED_ONLY_TYPES.has(error.type);
}

export function isTransportFailure(status: number): boolean {
  return status === 0 || status >= 500;
}

export function isRateLimited(error: AuthErrorEnvelope | null, status: number): boolean {
  if (status === 429) return true;
  return (error?.type != null && RATE_LIMIT_TYPES.has(error.type)) || error?.retry_after !== undefined;
}

function classifyByTypeOrStatus(status: number, error: AuthErrorEnvelope | null): ClassifiedError {
  const type = error?.type;
  if (type && VERIFIED_ONLY_TYPES.has(type)) {
    return { kind: "verified-only", fieldErrors: {}, message: verifyEmailNext() };
  }
  if (CREDENTIAL_STATUSES.has(status) || (type && CREDENTIAL_TYPES.has(type))) {
    return { kind: "credential", fieldErrors: {}, message: credentialFailureMessage() };
  }
  return {
    kind: "server",
    fieldErrors: {},
    message: error?.message ?? genericTryAgain(),
  };
}

export function classifyAuthError(
  status: number,
  error: AuthErrorEnvelope | null,
  fields: ReadonlyArray<string>,
): ClassifiedError {
  if (status === 0) {
    return { kind: "transport", fieldErrors: {}, message: networkError() };
  }
  if (isRateLimited(error, status)) {
    const seconds = error?.retry_after;
    return {
      kind: "rate-limit",
      fieldErrors: {},
      message: seconds ? auth_rate_limit_seconds({ seconds }) : rateLimit(),
    };
  }
  if (status >= 500) {
    return { kind: "server", fieldErrors: {}, message: genericTryAgain() };
  }
  if (error?.type === BANNED_TYPE) {
    const banNotice = readBanNotice(error);
    if (banNotice.reasonCode === DELETION_PENDING_REASON) {
      return { kind: "server", fieldErrors: {}, message: auth_account_deletion_pending() };
    }
    return { kind: "banned", fieldErrors: {}, message: "", banNotice };
  }
  const fieldErrors = extractFieldErrors(error, fields);
  if (status === 400 && Object.keys(fieldErrors).length > 0) {
    const first = Object.values(fieldErrors)[0];
    return { kind: "field", fieldErrors, message: first ?? error?.message ?? genericTryAgain() };
  }
  return classifyByTypeOrStatus(status, error);
}
