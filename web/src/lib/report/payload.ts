export const REPORT_TARGET_KINDS = ["post", "comment", "translation"] as const;
export type ReportTargetKind = (typeof REPORT_TARGET_KINDS)[number];

export const REPORT_FORM_TARGET_KINDS = ["post", "comment"] as const satisfies readonly ReportTargetKind[];

export const REPORT_REASONS = [
  "spam",
  "harassment",
  "hate",
  "sexual",
  "violence",
  "copyright",
  "csam",
  "threat",
  "other",
] as const;
export type ReportReason = (typeof REPORT_REASONS)[number];

export const REPORT_DETAILS_MAX = 2000;

export interface ReportFormInput {
  readonly targetKind: ReportTargetKind;
  readonly targetId: string;
  readonly reason: ReportReason;
  readonly details: string;
  readonly contactEmail: string;
}

export interface ReportBody {
  target_kind: ReportTargetKind;
  target_id: string;
  reason: ReportReason;
  details?: string;
  contact_email?: string;
}

export type ReportBuild =
  | { readonly ok: true; readonly body: ReportBody }
  | { readonly ok: false; readonly error: "invalid_target" | "details_too_long" };

const TARGET_ID = /^[1-9]\d{0,9}$/;
const TRANSLATION_SOURCE_ID = /^[a-z]{2,3}\.[a-z0-9_-]{1,40}$/;
const POSITIVE_INT = /^[1-9]\d*$/;

function trimmedOrUndefined(raw: string): string | undefined {
  const value = raw.trim();
  return value === "" ? undefined : value;
}

export function isTranslationTarget(raw: string): boolean {
  const parts = raw.split(":");
  if (parts.length !== 3) return false;
  const [source = "", surah = "", ayah = ""] = parts;
  if (!TRANSLATION_SOURCE_ID.test(source) || !POSITIVE_INT.test(surah) || !POSITIVE_INT.test(ayah)) {
    return false;
  }
  return Number(surah) <= 114 && Number(ayah) <= 286;
}

function validTarget(kind: ReportTargetKind, targetId: string): boolean {
  if (kind === "translation") return isTranslationTarget(targetId);
  return TARGET_ID.test(targetId);
}

export function buildReportPayload(input: ReportFormInput): ReportBuild {
  const targetId = input.targetId.trim();
  if (!validTarget(input.targetKind, targetId)) return { ok: false, error: "invalid_target" };

  const details = trimmedOrUndefined(input.details);
  if (details !== undefined && details.length > REPORT_DETAILS_MAX) {
    return { ok: false, error: "details_too_long" };
  }

  const contactEmail = trimmedOrUndefined(input.contactEmail)?.toLowerCase();

  const body: ReportBody = {
    target_kind: input.targetKind,
    target_id: targetId,
    reason: input.reason,
  };
  if (details !== undefined) body.details = details;
  if (contactEmail !== undefined) body.contact_email = contactEmail;
  return { ok: true, body };
}
