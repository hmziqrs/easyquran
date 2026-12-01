import type { AuthErrorEnvelope } from "#lib/auth/auth-client.js";
import {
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

// The auth copy lives in the shared catalogue (messages/auth), which the native app reads too.
// Functions, not constants: each call reads the current locale.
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
/** A client-capability failure (WebAuthn missing/blocked), not a network one — never map these to networkError(). */
export const passkeyUnavailable = (): string => auth_passkey_unavailable();

export type ErrorKind =
  | "field"
  | "credential"
  | "banned"
  | "verified-only"
  | "rate-limit"
  | "transport"
  | "server";

/** Wire type of the banned response (AccountLocked, A20). Checked before any credential bucket. */
export const BANNED_TYPE = "AUTH_006";

/** What the banned screen may show: the reason code, and an appeal path once the server sends one. */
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

/* eslint-disable anti-slop/no-runtime-typeof -- readBanNotice is the JSON I/O-boundary parser for the banned payload; typeof is the only way to narrow untrusted wire values before any of them is rendered */
interface BanContextWire {
  readonly reasonCode?: unknown;
  readonly appealPath?: unknown;
}

/** Reads the banned payload. Unknown or malformed values are dropped, never rendered. */
export function readBanNotice(error: AuthErrorEnvelope | null): BanNotice {
  const context = error?.context;
  if (!context || typeof context !== "object") return { reasonCode: null, appealPath: null };
  // SAFETY: the guard above proved context is a non-null object; every field is typed unknown and re-checked by typeof before use
  const wire = context as BanContextWire;
  const code = wire.reasonCode;
  const appeal = wire.appealPath;
  return {
    reasonCode: typeof code === "string" && REASON_CODE_PATTERN.test(code) ? code : null,
    appealPath: typeof appeal === "string" && isSafeAppealPath(appeal) ? appeal : null,
  };
}
/* eslint-enable anti-slop/no-runtime-typeof */

// Wire shape of an auth-error `context` payload. A field's value may be a plain
// message string, a list of `{ message }` entries (validator-style), or one such
// object. The payload may also nest the map under an `errors` key.
interface ErrorContextNode {
  readonly message?: unknown;
  readonly errors?: unknown;
}
type FieldErrorContextValue = string | (string | ErrorContextNode)[] | ErrorContextNode;
type FieldErrorContext = Readonly<Record<string, FieldErrorContextValue>>;
type FieldErrors = Record<string, string>;

/* eslint-disable anti-slop/no-runtime-typeof -- pickFieldMessage is the JSON I/O-boundary parser for auth-error context values; typeof is the only way to discriminate string vs array vs object representations of parsed network data before any field is read */
function pickFieldMessage(value: FieldErrorContextValue | undefined): string | null {
  if (typeof value === "string" && value.trim()) return value;
  if (Array.isArray(value)) {
    for (const entry of value) {
      if (typeof entry === "string" && entry.trim()) return entry;
      if (entry && typeof entry === "object") {
        const msg = entry.message;
        if (typeof msg === "string" && msg.trim()) return msg;
      }
    }
  } else if (value && typeof value === "object") {
    const msg = value.message;
    if (typeof msg === "string" && msg.trim()) return msg;
  }
  return null;
}
/* eslint-enable anti-slop/no-runtime-typeof */

export function extractFieldErrors(error: AuthErrorEnvelope | null, fields: ReadonlyArray<string>) {
  // SAFETY: an empty object literal satisfies Record<string, string> (zero key/value pairs), so this cast only names the accumulator's concrete type
  const out = {} as FieldErrors;
  if (!error?.context) return out;
  // SAFETY: error.context is the parsed JSON body of an auth-error response (truthy after the guard); treated as an opaque field map whose values are narrowed by pickFieldMessage before any string is read
  const root = error.context as FieldErrorContext;
  // SAFETY: the typeof guard proved the chosen branch is a non-null object; the auth API contract defines it as a field-keyed error map, and each value is re-validated by pickFieldMessage
  const bucket =
    // eslint-disable-next-line anti-slop/no-runtime-typeof -- JSON boundary: typeof proves root.errors is an object map before we treat it as the field bucket
    (root.errors && typeof root.errors === "object" ? root.errors : root) as FieldErrorContext;
  for (const field of fields) {
    const msg = pickFieldMessage(bucket[field]);
    if (msg) out[field] = msg;
  }
  return out;
}

const CREDENTIAL_STATUSES = new Set([401, 403, 404]);
const CREDENTIAL_TYPES = new Set(["AUTH_001", "AUTH_002", "AUTH_003", "AUTH_004", "AUTH_009"]);
const RATE_LIMIT_TYPES = new Set(["AUTH_007", "SRV_004"]);
export const VERIFIED_ONLY_TYPES = new Set(["AUTH_008"]);

export function isVerifiedOnlyError(error: AuthErrorEnvelope | null): boolean {
  if (!error?.type) return false;
  return VERIFIED_ONLY_TYPES.has(error.type);
}

export function isTransportFailure(status: number): boolean {
  return status === 0 || status >= 500;
}

export function isRateLimited(error: AuthErrorEnvelope | null, status: number): boolean {
  if (status === 429) return true;
  return (
    (error?.type != null && RATE_LIMIT_TYPES.has(error.type)) || error?.retry_after !== undefined
  );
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
    return { kind: "banned", fieldErrors: {}, message: "", banNotice: readBanNotice(error) };
  }
  const fieldErrors = extractFieldErrors(error, fields);
  const isValidationError = status === 400 && Object.keys(fieldErrors).length > 0;
  if (isValidationError) {
    const first = Object.values(fieldErrors)[0];
    return { kind: "field", fieldErrors, message: first ?? error?.message ?? genericTryAgain() };
  }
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
