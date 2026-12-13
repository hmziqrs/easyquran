import type { JSX } from "nsh";
import { signal } from "nsh";
import { createForm, inputProps } from "nsh-form";

import { replaceRoute } from "../../shell/router";
import { getAuth, tr } from "../../stores/app";
import { asRecord, str } from "../settings/shape";
import { BannedNotice } from "./BannedNotice";
import { authErrorMessage } from "./errors";
import { AuthField, AuthInput, AuthPage, fieldError, FooterLink, FormMessage, SocialSignIn, SubmitButton } from "./kit";
import { emailRule, signInPasswordRule } from "./rules";
import { afterSignIn, AUTH_ROUTES, banInfo } from "./session";

export function LoginScreen(): JSX.Element {
  const error = signal<string | null>(null);
  const attempted = signal(false);
  const form = createForm(() => ({
    defaultValues: { email: "", password: "" },
    onSubmit: async ({ value }: { value: { email: string; password: string } }) => {
      error.set(null);
      try {
        const step = asRecord(await getAuth().logIn(value.email.trim(), value.password));
        if (str(step, "step") === "totpRequired") {
          replaceRoute(AUTH_ROUTES.totp);
          return;
        }
        afterSignIn(step?.user);
      } catch (failure) {
        if (banInfo() !== null) return;
        error.set(authErrorMessage(failure));
      }
    },
  }));
  const submitting = form.useStore((state) => state.isSubmitting);
  const submit = () => {
    attempted.set(true);
    void form.handleSubmit();
  };
  return (
    <AuthPage
      title={tr("auth_sign_in", "Sign in")}
      subtitle={tr("auth_sign_in_subheading", "Welcome back.")}
      testID="auth-login"
    >
      <If when={banInfo()}>
        {(ban) => <BannedNotice ban={ban()} />}
      </If>
      <form.Field name="email" validators={{ onChange: ({ value }) => emailRule(value), onSubmit: ({ value }) => emailRule(value) }}>
        {(field) => (
          <AuthField label={tr("auth_field_email", "Email")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              placeholder={tr("auth_email_placeholder", "you@example.com")}
              keyboardType="email-address"
              autoComplete="email"
              returnKeyType="next"
              accessibilityLabel={tr("auth_field_email", "Email")}
              testID="login-email"
            />
          </AuthField>
        )}
      </form.Field>
      <form.Field
        name="password"
        validators={{ onChange: ({ value }) => signInPasswordRule(value), onSubmit: ({ value }) => signInPasswordRule(value) }}
      >
        {(field) => (
          <AuthField label={tr("auth_field_password", "Password")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              masked
              placeholder={tr("auth_password_placeholder", "Your password")}
              autoComplete="current-password"
              returnKeyType="go"
              accessibilityLabel={tr("auth_field_password", "Password")}
              testID="login-password"
              onSubmit={submit}
            />
          </AuthField>
        )}
      </form.Field>
      <FormMessage error={error()} />
      <SubmitButton title={tr("auth_sign_in", "Sign in")} pending={submitting()} testID="login-submit" onPress={submit} />
      <SocialSignIn onError={(message) => error.set(message)} />
      <FooterLink
        prompt={tr("auth_forgot_password_prompt", "Forgot your password?")}
        link={tr("auth_reset_password_link", "Reset it")}
        to={AUTH_ROUTES.forgotPassword}
        testID="login-forgot"
      />
      <FooterLink
        prompt={tr("auth_no_account_prompt", "No account?")}
        link={tr("auth_create_one_link", "Create one")}
        to={AUTH_ROUTES.register}
        replace
        testID="login-register"
      />
    </AuthPage>
  );
}
