import type { JSX } from "nsh";
import { signal } from "nsh";
import { createForm, inputProps } from "nsh-form";

import { replaceRoute } from "../../shell/router";
import { getAuth, tr } from "../../stores/app";
import { asRecord } from "../settings/shape";
import { authErrorMessage, classifyAuthError } from "./errors";
import { AuthField, AuthInput, AuthPage, fieldError, FooterLink, FormMessage, SubmitButton } from "./kit";
import { sixDigitRule } from "./rules";
import { afterSignIn, AUTH_ROUTES, phaseName } from "./session";

export function TotpScreen(): JSX.Element {
  const error = signal<string | null>(null);
  const attempted = signal(false);
  const form = createForm(() => ({
    defaultValues: { code: "" },
    onSubmit: async ({ value }: { value: { code: string } }) => {
      error.set(null);
      try {
        const step = asRecord(await getAuth().submitTotp(value.code.trim()));
        afterSignIn(step?.user);
      } catch (failure) {
        if (classifyAuthError(failure).kind === "expired" || phaseName() !== "pendingTotp") {
          error.set(tr("auth_sign_in_expired", "Your sign-in session expired. Please start again."));
          return;
        }
        error.set(authErrorMessage(failure));
      }
    },
  }));
  const submitting = form.useStore((state) => state.isSubmitting);
  const submit = () => {
    attempted.set(true);
    void form.handleSubmit();
  };
  const cancel = async () => {
    await getAuth().cancelTotp();
    replaceRoute(AUTH_ROUTES.login);
  };
  return (
    <AuthPage
      title={tr("auth_totp_heading", "Two-factor code")}
      subtitle={tr("auth_totp_subheading", "Enter the 6-digit code from your authenticator app.")}
      testID="auth-totp"
    >
      <form.Field name="code" validators={{ onChange: ({ value }) => sixDigitRule(value), onSubmit: ({ value }) => sixDigitRule(value) }}>
        {(field) => (
          <AuthField label={tr("auth_field_authentication_code", "Authentication code")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              keyboardType="number-pad"
              maxLength={6}
              autoComplete="one-time-code"
              autoFocus
              accessibilityLabel={tr("auth_field_authentication_code", "Authentication code")}
              testID="totp-code"
              onSubmit={submit}
            />
          </AuthField>
        )}
      </form.Field>
      <FormMessage error={error()} />
      <SubmitButton title={tr("auth_continue", "Continue")} pending={submitting()} testID="totp-submit" onPress={submit} />
      <FooterLink
        link={tr("auth_use_different_account", "Use a different account")}
        to={AUTH_ROUTES.login}
        testID="totp-cancel"
        onPress={cancel}
      />
    </AuthPage>
  );
}
