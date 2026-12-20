import { safeParse, type BaseIssue, type GenericSchema } from "valibot";

export type FieldErrorMap = Readonly<Record<string, string>>;

type Issue = BaseIssue<unknown>;

export function issuesToFieldErrors(issues: ReadonlyArray<Issue>) {
  const out: Record<string, string> = {};
  for (const issue of issues) {
    const key = issue.path?.[0]?.key;
    if (typeof key !== "string") continue;
    out[key] ??= issue.message;
  }
  return out satisfies FieldErrorMap;
}

export class ServerFieldErrors {
  #errors = $state<Record<string, string>>({});

  get current(): FieldErrorMap {
    return this.#errors;
  }

  adopt(errors: FieldErrorMap): void {
    this.#errors = { ...errors };
  }

  clearField(name: string): void {
    if (this.#errors[name] === undefined) return;
    const next = { ...this.#errors };
    delete next[name];
    this.#errors = next;
  }

  clearAll(): void {
    if (Object.keys(this.#errors).length === 0) return;
    this.#errors = {};
  }
}

export function dynamicValidator<TValues>(
  schema: GenericSchema<TValues>,
): (args: { value: TValues }) => { fields: Record<string, string> } | undefined {
  return ({ value }) => {
    const result = safeParse(schema, value);
    if (result.success) return undefined;
    return { fields: { ...issuesToFieldErrors(result.issues) } };
  };
}

export function fieldError(errors: ReadonlyArray<unknown>): string | null {
  for (const error of errors) {
    if (typeof error === "string" && error) return error;
    if (!error) continue;
    if (typeof error === "object" && "message" in error) {
      const message = error.message;
      if (typeof message === "string" && message) return message;
    }
  }
  return null;
}
