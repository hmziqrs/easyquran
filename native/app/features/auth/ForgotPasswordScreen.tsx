import type { JSX } from "nsh";
import { signal } from "nsh";
import { createForm, inputProps } from "nsh-form";
import { Button } from "shadcn-nsh/button";

import { replaceRoute } from "../../shell/router";
import { AuthStore, getAuth, tr } from "../../stores/app";
import { asRecord, str } from "../settings/shape";
import { authErrorMessage } from "./errors";
import { AuthField, AuthInput, AuthPage, fieldError, FooterLink, FormMessage, SubmitButton } from "./kit";
import { confirmRule, emailRule, passwordRule, sixDigitRule } from "./rules";
import { AUTH_ROUTES } from "./session";

export type ForgotStep = "request" | "verify" | "reset" | "done";

interface ForgotValues {
  email: string;
  code: string;
  password: string;
  confirmPassword: string;
}

const STEP_COPY: Record<ForgotStep, { title: [string, string]; subtitle: [string, string]; submit: [string, string] }> = {
  request: {
    title: ["auth_forgot_heading", "Reset your password"],
    subtitle: ["auth_forgot_subheading", "Enter your account email and we'll send a reset code to it."],
    submit: ["auth_forgot_submit", "Send reset code"],
  },
  verify: {
    title: ["auth_forgot_code_heading", "Enter your reset code"],
    subtitle: ["auth_forgot_code_subheading", "We sent a 6-digit code to your email."],
    submit: ["auth_forgot_code_submit", "Verify code"],
  },
  reset: {
    title: ["auth_forgot_new_heading", "Set a new password"],
    subtitle: ["auth_forgot_new_subheading", "Choose a strong password of at least 12 characters."],
    submit: ["auth_forgot_reset_submit", "Reset password"],
  },
  done: {
    title: ["auth_forgot_done_heading", "Password reset"],
    subtitle: ["auth_forgot_done_body", "Your password has been reset."],
    submit: ["auth_back_to_sign_in", "Back to sign in"],
  },
};

function copy(entry: [string, string]): string {
  return tr(entry[0], entry[1]);
}

export function ForgotPasswordScreen(): JSX.Element {
  const step = signal<ForgotStep>("request");
  const error = signal<string | null>(null);
  const notice = signal<string | null>(null);
  const attempted = signal(false);
  let resetToken: string | null = null;

  async function request(value: ForgotValues): Promise<void> {
    await getAuth().forgotPassword(value.email.trim());
    notice.set(tr("auth_reset_code_sent", "If an account exists for that email, a reset code is on its way."));
    attempted.set(false);
    step.set("verify");
  }

  async function verify(value: ForgotValues): Promise<void> {
    const reply = asRecord(
      await getAuth().request("POST", "/forgot_password/v1/verify", { email: value.email.trim(), code: value.code.trim() }),
    );
    const token = str(asRecord(reply?.body ?? null), "reset_token");
    if (token === null) {
      error.set(tr("auth_generic_try_again", "Something went wrong. Please try again."));
      return;
    }
    resetToken = token;
    notice.set(null);
    attempted.set(false);
    step.set("reset");
  }

  async function reset(value: ForgotValues): Promise<void> {
    if (resetToken === null) {
      step.set("request");
      error.set(tr("auth_reset_expired", "Your reset session expired. Please start again."));
      return;
    }
    await getAuth().request("POST", "/forgot_password/v1/reset", {
      reset_token: resetToken,
      password: value.password,
      confirm_password: value.confirmPassword,
    });
    resetToken = null;
    step.set("done");
  }

  const runners: Record<ForgotStep, (value: ForgotValues) => Promise<void>> = {
    request,
    verify,
    reset,
    done: async () => replaceRoute(AUTH_ROUTES.login),
  };

  const form = createForm(() => ({
    defaultValues: { email: "", code: "", password: "", confirmPassword: "" } as ForgotValues,
    onSubmit: async ({ value }: { value: ForgotValues }) => {
      error.set(null);
      try {
        await runners[step()](value);
      } catch (failure) {
        error.set(authErrorMessage(failure, "auth_reset_expired"));
      }
    },
  }));
  const submitting = form.useStore((state) => state.isSubmitting);
  const password = form.useStore((state) => state.values.password);
  const submit = () => {
    attempted.set(true);
    void form.handleSubmit();
  };
  const onStep = (target: ForgotStep, rule: (value: string) => string | undefined) => ({
    onChange: ({ value }: { value: string }) => (step() === target ? rule(value) : undefined),
    onSubmit: ({ value }: { value: string }) => (step() === target ? rule(value) : undefined),
  });

  return (
    <If
      when={!AuthStore.signedIn()}
      else={
        <AuthPage title={copy(STEP_COPY.request.title)} subtitle={tr("auth_already_signed_in_reset", "")} testID="auth-forgot-signed-in" />
      }
    >
      <AuthPage title={copy(STEP_COPY[step()].title)} subtitle={copy(STEP_COPY[step()].subtitle)} testID="auth-forgot">
        <If when={step() === "request"}>
          <form.Field name="email" validators={onStep("request", emailRule)}>
            {(field) => (
              <AuthField label={tr("auth_field_email", "Email")} error={fieldError(field, attempted())}>
                <AuthInput
                  {...inputProps(field)}
                  keyboardType="email-address"
                  autoComplete="email"
                  placeholder={tr("auth_email_placeholder", "you@example.com")}
                  accessibilityLabel={tr("auth_field_email", "Email")}
                  testID="forgot-email"
                  onSubmit={submit}
                />
              </AuthField>
            )}
          </form.Field>
        </If>
        <If when={step() === "verify"}>
          <form.Field name="code" validators={onStep("verify", sixDigitRule)}>
            {(field) => (
              <AuthField label={tr("auth_forgot_code_label", "Reset code")} error={fieldError(field, attempted())}>
                <AuthInput
                  {...inputProps(field)}
                  keyboardType="number-pad"
                  maxLength={6}
                  autoComplete="one-time-code"
                  accessibilityLabel={tr("auth_forgot_code_label", "Reset code")}
                  testID="forgot-code"
                  onSubmit={submit}
                />
              </AuthField>
            )}
          </form.Field>
        </If>
        <If when={step() === "reset"}>
          <form.Field name="password" validators={onStep("reset", passwordRule)}>
            {(field) => (
              <AuthField label={tr("auth_forgot_new_password", "New password")} error={fieldError(field, attempted())}>
                <AuthInput
                  {...inputProps(field)}
                  masked
                  autoComplete="new-password"
                  placeholder={tr("auth_password_min_placeholder", "At least 12 characters")}
                  accessibilityLabel={tr("auth_forgot_new_password", "New password")}
                  testID="forgot-password"
                />
              </AuthField>
            )}
          </form.Field>
          <form.Field name="confirmPassword" validators={onStep("reset", (value) => confirmRule(password(), value))}>
            {(field) => (
              <AuthField label={tr("auth_forgot_confirm_new_password", "Confirm new password")} error={fieldError(field, attempted())}>
                <AuthInput
                  {...inputProps(field)}
                  masked
                  autoComplete="new-password"
                  accessibilityLabel={tr("auth_forgot_confirm_new_password", "Confirm new password")}
                  testID="forgot-confirm"
                  onSubmit={submit}
                />
              </AuthField>
            )}
          </form.Field>
        </If>
        <FormMessage error={error()} notice={notice()} />
        <SubmitButton title={copy(STEP_COPY[step()].submit)} pending={submitting()} testID="forgot-submit" onPress={submit} />
        <If when={step() !== "done"}>
          <FooterLink
            prompt={tr("auth_forgot_remembered_prompt", "Remembered it?")}
            link={tr("auth_back_to_sign_in", "Back to sign in")}
            to={AUTH_ROUTES.login}
            replace
            testID="forgot-back"
          />
        </If>
        <If when={step() === "verify"}>
          <Button variant="ghost" testID="forgot-restart" onPress={() => step.set("request")}>
            {tr("auth_verify_resend", "Resend code")}
          </Button>
        </If>
      </AuthPage>
    </If>
  );
}
