import type { JSX } from "nsh";
import { signal } from "nsh";
import { createForm, inputProps } from "nsh-form";

import { replaceRoute } from "../../shell/router";
import { getAuth, PlatformStore, tr } from "../../stores/app";
import { epochToIsoDate, PlatformDate } from "../../ui";
import { asRecord, str } from "../settings/shape";
import { authErrorMessage } from "./errors";
import { AuthField, AuthInput, AuthPage, fieldError, FooterLink, FormMessage, SocialSignIn, SubmitButton } from "./kit";
import { confirmRule, dateOfBirthRule, emailRule, nameRule, passwordRule } from "./rules";
import { afterSignIn, AUTH_ROUTES } from "./session";

interface RegisterValues {
  name: string;
  email: string;
  password: string;
  confirmPassword: string;
  dateOfBirth: string;
}

export function RegisterScreen(): JSX.Element {
  const error = signal<string | null>(null);
  const attempted = signal(false);
  const form = createForm(() => ({
    defaultValues: { name: "", email: "", password: "", confirmPassword: "", dateOfBirth: "" } as RegisterValues,
    onSubmit: async ({ value }: { value: RegisterValues }) => {
      error.set(null);
      const auth = getAuth();
      try {
        await auth.register(value.name.trim(), value.email.trim(), value.password, value.dateOfBirth, null);
      } catch (failure) {
        error.set(authErrorMessage(failure));
        return;
      }
      try {
        const step = asRecord(await auth.logIn(value.email.trim(), value.password));
        if (str(step, "step") === "totpRequired") {
          replaceRoute(AUTH_ROUTES.totp);
          return;
        }
        afterSignIn(step?.user);
      } catch (failure) {
        PlatformStore.breadcrumb("sign-in after register failed");
        error.set(authErrorMessage(failure));
        replaceRoute(AUTH_ROUTES.login);
      }
    },
  }));
  const submitting = form.useStore((state) => state.isSubmitting);
  const password = form.useStore((state) => state.values.password);
  const submit = () => {
    attempted.set(true);
    void form.handleSubmit();
  };
  return (
    <AuthPage
      title={tr("auth_register_heading", "Create your account")}
      subtitle={tr("auth_register_subheading", "A free account syncs your bookmarks.")}
      testID="auth-register"
    >
      <form.Field name="name" validators={{ onChange: ({ value }) => nameRule(value), onSubmit: ({ value }) => nameRule(value) }}>
        {(field) => (
          <AuthField label={tr("auth_field_display_name", "Display name")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              autoCapitalize="words"
              autoComplete="name"
              placeholder={tr("auth_display_name_placeholder", "Your name")}
              accessibilityLabel={tr("auth_field_display_name", "Display name")}
              testID="register-name"
            />
          </AuthField>
        )}
      </form.Field>
      <form.Field name="email" validators={{ onChange: ({ value }) => emailRule(value), onSubmit: ({ value }) => emailRule(value) }}>
        {(field) => (
          <AuthField label={tr("auth_field_email", "Email")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              keyboardType="email-address"
              autoComplete="email"
              placeholder={tr("auth_email_placeholder", "you@example.com")}
              accessibilityLabel={tr("auth_field_email", "Email")}
              testID="register-email"
            />
          </AuthField>
        )}
      </form.Field>
      <form.Field
        name="password"
        validators={{ onChange: ({ value }) => passwordRule(value), onSubmit: ({ value }) => passwordRule(value) }}
      >
        {(field) => (
          <AuthField label={tr("auth_field_password", "Password")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              masked
              autoComplete="new-password"
              placeholder={tr("auth_password_min_placeholder", "At least 12 characters")}
              accessibilityLabel={tr("auth_field_password", "Password")}
              testID="register-password"
            />
          </AuthField>
        )}
      </form.Field>
      <form.Field
        name="confirmPassword"
        validators={{
          onChange: ({ value }) => confirmRule(password(), value),
          onSubmit: ({ value }) => confirmRule(password(), value),
        }}
      >
        {(field) => (
          <AuthField label={tr("auth_field_confirm_password", "Confirm password")} error={fieldError(field, attempted())}>
            <AuthInput
              {...inputProps(field)}
              masked
              autoComplete="new-password"
              placeholder={tr("auth_confirm_password_placeholder", "Re-enter your password")}
              accessibilityLabel={tr("auth_field_confirm_password", "Confirm password")}
              testID="register-confirm"
            />
          </AuthField>
        )}
      </form.Field>
      <form.Field
        name="dateOfBirth"
        validators={{ onChange: ({ value }) => dateOfBirthRule(value), onSubmit: ({ value }) => dateOfBirthRule(value) }}
      >
        {(field) => (
          <AuthField
            label={tr("auth_field_date_of_birth", "Date of birth")}
            hint={tr("auth_field_date_of_birth_hint", "")}
            error={fieldError(field, attempted())}
          >
            <PlatformDate
              value={null}
              label={tr("auth_field_date_of_birth", "Date of birth")}
              placeholder="YYYY-MM-DD"
              testID="register-dob"
              onChange={(epoch) => field().handleChange(epochToIsoDate(epoch) ?? "")}
            />
          </AuthField>
        )}
      </form.Field>
      <FormMessage error={error()} />
      <SubmitButton
        title={tr("auth_create_account", "Create account")}
        pending={submitting()}
        testID="register-submit"
        onPress={submit}
      />
      <SocialSignIn onError={(message) => error.set(message)} />
      <FooterLink
        prompt={tr("auth_have_account_prompt", "Already have an account?")}
        link={tr("auth_sign_in", "Sign in")}
        to={AUTH_ROUTES.login}
        replace
        testID="register-login"
      />
    </AuthPage>
  );
}
