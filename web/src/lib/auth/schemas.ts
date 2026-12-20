import {
  check,
  forward,
  length,
  maxLength,
  minLength,
  nonEmpty,
  object,
  partialCheck,
  pipe,
  regex,
  string,
  trim,
  type InferOutput,
} from "valibot";

import { getAuthValidationCopy, type AuthValidationCopy } from "#lib/i18n/auth-validation-copy.js";

const EMAIL_RE = /^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]+$/;
const SIX_DIGITS_RE = /^[0-9]{6}$/;
const DATE_OF_BIRTH_RE = /^\d{4}-\d{2}-\d{2}$/;

export const PASSWORD_MIN = 12;
export const PASSWORD_MAX = 256;
export const EMAIL_CODE_LEN = 8;
const BACKUP_CODE_MIN = 6;
const BACKUP_CODE_MAX = 64;

function emailSchema(copy: AuthValidationCopy) {
  return pipe(string(), trim(), nonEmpty(copy.emailRequired), regex(EMAIL_RE, copy.emailInvalid));
}

function passwordSchema(copy: AuthValidationCopy) {
  return pipe(
    string(),
    nonEmpty(copy.passwordRequired),
    minLength(PASSWORD_MIN, copy.passwordMin),
    maxLength(PASSWORD_MAX, copy.passwordMax),
  );
}

function confirmPasswordSchema(copy: AuthValidationCopy) {
  return pipe(string(), nonEmpty(copy.confirmRequired));
}

function totpCodeSchema(copy: AuthValidationCopy) {
  return pipe(string(), trim(), nonEmpty(copy.codeRequired), regex(SIX_DIGITS_RE, copy.codeDigits));
}

function emailCodeSchema(copy: AuthValidationCopy) {
  return pipe(string(), trim(), nonEmpty(copy.codeRequired), length(EMAIL_CODE_LEN, copy.codeLength8));
}

function resetCodeSchema(copy: AuthValidationCopy) {
  return pipe(string(), trim(), nonEmpty(copy.codeRequired), regex(SIX_DIGITS_RE, copy.codeDigits));
}

export function loginSchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return object({ email: emailSchema(copy), password: passwordSchema(copy) });
}

export function totpSchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return object({ code: totpCodeSchema(copy) });
}

function isValidDateOfBirth(value: string): boolean {
  if (!DATE_OF_BIRTH_RE.test(value)) return false;
  const [year, month, day] = value.split("-").map(Number) as [number, number, number];
  const date = new Date(Date.UTC(year, month - 1, day));
  if (date.getUTCFullYear() !== year || date.getUTCMonth() !== month - 1 || date.getUTCDate() !== day) {
    return false;
  }
  return date.getTime() <= Date.now();
}

export function registerSchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return pipe(
    object({
      name: pipe(string(), trim(), nonEmpty(copy.nameRequired), maxLength(120, copy.nameMax)),
      email: emailSchema(copy),
      password: passwordSchema(copy),
      confirm_password: confirmPasswordSchema(copy),
      date_of_birth: pipe(string(), nonEmpty(copy.dobRequired), check(isValidDateOfBirth, copy.dobInvalid)),
    }),
    forward(
      partialCheck(
        [["password"], ["confirm_password"]],
        (input) => input.password === input.confirm_password,
        copy.confirmMismatch,
      ),
      ["confirm_password"],
    ),
  );
}

export function forgotRequestSchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return object({ email: emailSchema(copy) });
}

export function forgotVerifySchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return object({ code: resetCodeSchema(copy) });
}

export function resetPasswordSchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return pipe(
    object({
      password: passwordSchema(copy),
      confirm_password: confirmPasswordSchema(copy),
    }),
    forward(
      partialCheck(
        [["password"], ["confirm_password"]],
        (input) => input.password === input.confirm_password,
        copy.confirmMismatch,
      ),
      ["confirm_password"],
    ),
  );
}

export function verifyEmailSchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return object({ code: emailCodeSchema(copy) });
}

export function twoFactorVerifySchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return object({ code: totpCodeSchema(copy) });
}

export function twoFactorDisableSchema(copy: AuthValidationCopy = getAuthValidationCopy()) {
  return object({
    code: pipe(
      string(),
      trim(),
      nonEmpty(copy.codeRequired),
      check((value) => value.length >= BACKUP_CODE_MIN && value.length <= BACKUP_CODE_MAX, copy.backupCodeInvalid),
    ),
  });
}

export type LoginValues = InferOutput<ReturnType<typeof loginSchema>>;
export type TotpValues = InferOutput<ReturnType<typeof totpSchema>>;
export type RegisterValues = InferOutput<ReturnType<typeof registerSchema>>;
export type ForgotRequestValues = InferOutput<ReturnType<typeof forgotRequestSchema>>;
export type ForgotVerifyValues = InferOutput<ReturnType<typeof forgotVerifySchema>>;
export type ResetPasswordValues = InferOutput<ReturnType<typeof resetPasswordSchema>>;
export type VerifyEmailValues = InferOutput<ReturnType<typeof verifyEmailSchema>>;
export type TwoFactorVerifyValues = InferOutput<ReturnType<typeof twoFactorVerifySchema>>;
export type TwoFactorDisableValues = InferOutput<ReturnType<typeof twoFactorDisableSchema>>;
