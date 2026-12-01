import * as v from "valibot";

import {
  authClient,
  isWireObject,
  type AuthClient,
  type AuthErrorEnvelope,
} from "#lib/auth/auth-client.js";
import {
  auth_fresh_check_credentials,
  auth_fresh_confirm_failed,
  auth_fresh_required,
  auth_fresh_too_many,
} from "#lib/i18n/m/auth.js";

const statusSchema = v.object({
  ready: v.boolean(),
  has_password: v.boolean(),
  two_fa_enabled: v.boolean(),
});

export type FreshAuthStatus = v.InferOutput<typeof statusSchema>;

export function isFreshAuthenticationRequired(error: AuthErrorEnvelope | null): boolean {
  return isWireObject(error?.context) && error.context.reason === "fresh_auth_required";
}

export const freshAuthRequired = (): string => auth_fresh_required();

export class FreshAuthClient {
  constructor(readonly client: AuthClient = authClient) {}

  async status(): Promise<FreshAuthStatus | null> {
    const result = await this.client.get<FreshAuthStatus>("/auth/v1/reauth/status");
    if (!result.ok) return null;
    const parsed = v.safeParse(statusSchema, result.data);
    return parsed.success ? parsed.output : null;
  }

  async confirm(password: string, code?: string): Promise<string | null> {
    const result = await this.client.unsafeRequest<{ ready: boolean }>("/auth/v1/reauth", {
      method: "POST",
      body: { password, code: code || undefined },
    });
    if (result.ok && result.data?.ready === true) return null;
    if (result.status === 429) return auth_fresh_too_many();
    if (result.status === 400 || result.status === 401)
      return auth_fresh_check_credentials();
    return auth_fresh_confirm_failed();
  }
}

export const freshAuthClient = new FreshAuthClient();
