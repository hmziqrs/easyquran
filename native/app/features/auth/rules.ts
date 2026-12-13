import { tr } from "../../stores/app";

export const PASSWORD_MIN = 12;
export const PASSWORD_MAX = 256;
export const NAME_MAX = 120;
export const EMAIL_CODE_LEN = 8;
export const APPEAL_STATEMENT_MAX = 2000;

const EMAIL_PATTERN = /^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]+$/u;
const SIX_DIGITS = /^[0-9]{6}$/u;
const ISO_DATE = /^([0-9]{4})-([0-9]{2})-([0-9]{2})$/u;
const APPEAL_TOKEN = /^[0-9a-f]{64}$/u;

export type RuleResult = string | undefined;

export function emailRule(value: string): RuleResult {
  const trimmed = value.trim();
  if (trimmed === "") return tr("auth_error_email_required", "Enter your email address.");
  if (!EMAIL_PATTERN.test(trimmed)) return tr("auth_error_email_invalid", "Enter a valid email address.");
  return undefined;
}

export function signInPasswordRule(value: string): RuleResult {
  if (value === "") return tr("auth_error_password_required", "Enter your password.");
  return undefined;
}

export function passwordRule(value: string): RuleResult {
  if (value === "") return tr("auth_error_password_required", "Enter your password.");
  if (value.length < PASSWORD_MIN) return tr("auth_error_password_min", "Password must be at least 12 characters.");
  if (value.length > PASSWORD_MAX) return tr("auth_error_password_max", "Password must be 256 characters or fewer.");
  return undefined;
}

export function confirmRule(password: string, confirm: string): RuleResult {
  if (confirm === "") return tr("auth_error_confirm_required", "Re-enter your password to confirm it.");
  if (passwordRule(password) !== undefined) return undefined;
  if (confirm !== password) return tr("auth_error_confirm_mismatch", "Passwords do not match.");
  return undefined;
}

export function nameRule(value: string): RuleResult {
  const trimmed = value.trim();
  if (trimmed === "") return tr("auth_error_name_required", "Enter your display name.");
  if (trimmed.length > NAME_MAX) return tr("auth_error_name_max", "Display name must be 120 characters or fewer.");
  return undefined;
}

export function sixDigitRule(value: string): RuleResult {
  const trimmed = value.trim();
  if (trimmed === "") return tr("auth_error_code_required", "Enter the code.");
  if (!SIX_DIGITS.test(trimmed)) return tr("auth_error_code_digits", "The code is 6 digits.");
  return undefined;
}

export function emailCodeRule(value: string): RuleResult {
  const trimmed = value.trim();
  if (trimmed === "") return tr("auth_error_code_required", "Enter the code.");
  if (trimmed.length !== EMAIL_CODE_LEN) return tr("auth_error_code_length_8", "The code is 8 characters.");
  return undefined;
}

export function isPastDate(value: string, now: Date = new Date()): boolean {
  const match = ISO_DATE.exec(value);
  if (match === null) return false;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(Date.UTC(year, month - 1, day));
  if (date.getUTCFullYear() !== year || date.getUTCMonth() !== month - 1 || date.getUTCDate() !== day) return false;
  return date.getTime() <= now.getTime();
}

export function dateOfBirthRule(value: string): RuleResult {
  if (value === "") return tr("auth_error_dob_required", "Enter your date of birth.");
  if (!isPastDate(value)) return tr("auth_error_dob_invalid", "Enter a valid date of birth that is not in the future.");
  return undefined;
}

export function appealTokenFromInput(input: string): string | null {
  const trimmed = input.trim();
  const marker = "/appeal/";
  const at = trimmed.lastIndexOf(marker);
  const candidate = at >= 0 ? trimmed.slice(at + marker.length) : trimmed;
  const token = candidate.replace(/[/?#].*$/u, "");
  if (!APPEAL_TOKEN.test(token)) return null;
  return token;
}

export function appealStatementRule(value: string): RuleResult {
  const length = [...value.trim()].length;
  if (length < 1 || length > APPEAL_STATEMENT_MAX) {
    return tr("appeal_statement_invalid", "Write a statement of 1 to 2000 characters.");
  }
  return undefined;
}
