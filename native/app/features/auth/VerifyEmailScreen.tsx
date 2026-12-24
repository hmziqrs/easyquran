import type { JSX } from "nsh";
import { signal, View } from "nsh";
import { createForm, inputProps } from "nsh-form";
import { Button } from "shadcn-nsh/button";

import { openRoute, popToRoot, replaceRoute } from "../../shell/router";
import { AuthStore, getAuth, getSync, PlatformStore, tr } from "../../stores/app";
import { authErrorMessage } from "./errors";
import { AuthField, AuthInput, AuthPage, fieldError, FooterLink, FormMessage, SubmitButton } from "./kit";
import { emailCodeRule, EMAIL_CODE_LEN } from "./rules";
import { AUTH_ROUTES, phaseName } from "./session";

function goToReader(): void {
  popToRoot();
  openRoute("/");
}

function Done(props: { heading: string; body: string; action: string }): JSX.Element {
  return (
    <AuthPage title={props.heading} subtitle={props.body} testID="auth-verify-done">
      <Button testID="verify-continue" onPress={goToReader}>
        {props.action}
      </Button>
    </AuthPage>
  );
}

function VerifyForm(props: { onDone: () => void }): JSX.Element {
  const error = signal<string | null>(null);
  const notice = signal<string | null>(tr("auth_verify_email_next", ""));
  const attempted = signal(false);
  const resending = signal(false);
  const form = createForm(() => ({
    defaultValues: { code: "" },
    onSubmit: async ({ value }: { value: { code: string } }) => {
      error.set(null);
      notice.set(null);
      try {
        await getAuth().verifyEmail(value.code.trim());
        await AuthStore.refresh();
        props.onDone();
      } catch (failure) {
        error.set(authErrorMessage(failure, "auth_session_expired"));
      }
    },
  }));
  const submitting = form.useStore((state) => state.isSubmitting);
  const submit = () => {
    attempted.set(true);
    void form.handleSubmit();
  };
  const resend = async () => {
    resending.set(true);
    error.set(null);
    try {
      await getAuth().resendVerification();
      notice.set(tr("auth_account_exists_resend", "A new verification code has been sent."));
    } catch (failure) {
      error.set(authErrorMessage(failure, "auth_session_expired"));
    } finally {
      resending.set(false);
    }
  };
  const switchAccount = async () => {
    error.set(null);
    notice.set(null);
    try {
      await getAuth().logOut(null);
    } catch (failure) {
      PlatformStore.report(failure);
      error.set(authErrorMessage(failure, "auth_session_expired"));
      return;
    }
    try {
      await getSync().signOut();
    } catch (failure) {
      PlatformStore.report(failure);
    }
    replaceRoute(AUTH_ROUTES.login);
  };
  return (
    <AuthPage
      title={tr("auth_verify_heading", "Verify your email")}
      subtitle={tr("auth_verify_subheading", "Enter the code we sent to your inbox.")}
      testID="auth-verify"
    >
      <form.Field name="code" validators={{ onChange: ({ value }) => emailCodeRule(value), onSubmit: ({ value }) => emailCodeRule(value) }}>
        {(field) => (
          <AuthField label={tr("auth_verify_code_label", "Verification code")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              maxLength={EMAIL_CODE_LEN}
              autoComplete="one-time-code"
              accessibilityLabel={tr("auth_verify_code_label", "Verification code")}
              testID="verify-code"
              onSubmit={submit}
            />
          </AuthField>
        )}
      </form.Field>
      <FormMessage error={error()} notice={notice()} />
      <SubmitButton title={tr("auth_verify_submit", "Confirm email")} pending={submitting()} testID="verify-submit" onPress={submit} />
      <View class="items-center">
        <Button variant="ghost" disabled={resending()} testID="verify-resend" onPress={() => void resend()}>
          {resending() ? tr("auth_verify_sending", "Sending…") : tr("auth_verify_resend", "Resend code")}
        </Button>
      </View>
      <FooterLink
        prompt={tr("auth_verify_switch_prompt", "Need to switch accounts?")}
        link={tr("auth_use_different_account", "Use a different account")}
        to={AUTH_ROUTES.login}
        testID="verify-switch"
        onPress={() => void switchAccount()}
      />
    </AuthPage>
  );
}

export function VerifyEmailScreen(): JSX.Element {
  const done = signal(false);
  return (
    <If
      when={done()}
      else={
        <If
          when={phaseName() === "signedIn"}
          else={
            <If when={phaseName() === "unverified"} else={<NeedsSignIn />}>
              <VerifyForm onDone={() => done.set(true)} />
            </If>
          }
        >
          <Done
            heading={tr("auth_verify_already_heading", "You're verified")}
            body={tr("auth_verify_already_body", "Your email is already verified.")}
            action={tr("auth_verify_go_to_reader", "Go to the reader")}
          />
        </If>
      }
    >
      <Done
        heading={tr("auth_verify_done_heading", "Email verified")}
        body={tr("auth_verify_done_body", "Your account is ready.")}
        action={tr("auth_verify_continue_to_reader", "Continue to the reader")}
      />
    </If>
  );
}

function NeedsSignIn(): JSX.Element {
  return (
    <AuthPage
      title={tr("auth_verify_heading", "Verify your email")}
      subtitle={tr("auth_session_expired", "Your session expired. Please log in again.")}
      testID="auth-verify-signed-out"
    >
      <Button testID="verify-sign-in" onPress={() => replaceRoute(AUTH_ROUTES.login)}>
        {tr("auth_sign_in_again", "Sign in again")}
      </Button>
    </AuthPage>
  );
}
