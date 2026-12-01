<script lang="ts">
  import {
    auth_back_to_sign_in,
    auth_field_email,
    auth_forgot_code_heading,
    auth_forgot_code_label,
    auth_forgot_code_subheading,
    auth_forgot_code_submit,
    auth_forgot_confirm_new_password,
    auth_forgot_done_body,
    auth_forgot_done_heading,
    auth_forgot_heading,
    auth_forgot_new_heading,
    auth_forgot_new_password,
    auth_forgot_new_subheading,
    auth_forgot_remembered_prompt,
    auth_forgot_reset_submit,
    auth_forgot_subheading,
    auth_forgot_submit,
  } from "#lib/i18n/m/auth.js";
  import { goto } from "$app/navigation";
  import { createForm, revalidateLogic } from "@tanstack/svelte-form";
  import AuthForm from "#lib/auth/components/AuthForm.svelte";
  import AuthField from "#lib/auth/components/AuthField.svelte";
  import PasswordInput from "#lib/auth/components/PasswordInput.svelte";
  import { createForgotPasswordFlow } from "#lib/auth/flows.svelte.js";
  import {
    dynamicValidator,
    fieldError,
    ServerFieldErrors,
  } from "#lib/auth/form-validation.svelte.js";
  import { forgotRequestSchema, forgotVerifySchema, resetPasswordSchema } from "#lib/auth/schemas.js";

  const flow = createForgotPasswordFlow();

  const requestErrors = new ServerFieldErrors();
  const verifyErrors = new ServerFieldErrors();
  const resetErrors = new ServerFieldErrors();

  const requestForm = createForm(() => ({
    defaultValues: { email: flow.email },
    validationLogic: revalidateLogic({ mode: "submit", modeAfterSubmission: "change" }),
    validators: { onDynamic: dynamicValidator(forgotRequestSchema()) },
    onSubmit: async ({ value }) => {
      requestErrors.clearAll();
      flow.email = value.email.trim();
      const ok = await flow.request();
      if (!ok) requestErrors.adopt(flow.fieldErrors);
    },
  }));

  const verifyForm = createForm(() => ({
    defaultValues: { code: flow.code },
    validationLogic: revalidateLogic({ mode: "submit", modeAfterSubmission: "change" }),
    validators: { onDynamic: dynamicValidator(forgotVerifySchema()) },
    onSubmit: async ({ value }) => {
      verifyErrors.clearAll();
      flow.code = value.code.trim();
      const ok = await flow.verifyCode();
      if (!ok) verifyErrors.adopt(flow.fieldErrors);
    },
  }));

  const resetForm = createForm(() => ({
    defaultValues: { password: "", confirm_password: "" },
    validationLogic: revalidateLogic({ mode: "submit", modeAfterSubmission: "change" }),
    validators: { onDynamic: dynamicValidator(resetPasswordSchema()) },
    onSubmit: async ({ value }) => {
      resetErrors.clearAll();
      flow.password = value.password;
      flow.confirmPassword = value.confirm_password;
      const ok = await flow.reset();
      if (!ok) {
        resetErrors.adopt(flow.fieldErrors);
        return;
      }
      await goto("/login");
    },
  }));
</script>

{#if flow.step === "request"}
  <AuthForm
    heading={auth_forgot_heading()}
    subheading={auth_forgot_subheading()}
    submitLabel={auth_forgot_submit()}
    pending={flow.pending}
    serverError={flow.genericError}
    successNotice={flow.successMessage}
    onsubmit={() => requestForm.handleSubmit()}
  >
    <requestForm.Field name="email">
      {#snippet children(field)}
        <AuthField
          id="fp-email"
          name={field.name}
          label={auth_field_email()}
          type="email"
          autocomplete="email"
          value={field.state.value}
          error={fieldError(field.state.meta.errors) ?? requestErrors.current.email ?? null}
          oninput={(next) => {
            requestErrors.clearField(field.name);
            field.handleChange(next);
          }}
          onblur={field.handleBlur}
        />
      {/snippet}
    </requestForm.Field>
    {#snippet footer()}
      <span>{auth_forgot_remembered_prompt()} <a href="/login" class="text-accent hover:underline">{auth_back_to_sign_in()}</a></span>
    {/snippet}
  </AuthForm>
{:else if flow.step === "verify"}
  <AuthForm
    heading={auth_forgot_code_heading()}
    subheading={auth_forgot_code_subheading()}
    submitLabel={auth_forgot_code_submit()}
    pending={flow.pending}
    serverError={flow.genericError}
    onsubmit={() => verifyForm.handleSubmit()}
  >
    <verifyForm.Field name="code">
      {#snippet children(field)}
        <AuthField
          id="fp-code"
          name={field.name}
          label={auth_forgot_code_label()}
          type="text"
          inputmode="numeric"
          autocomplete="one-time-code"
          maxlength={6}
          value={field.state.value}
          error={fieldError(field.state.meta.errors) ?? verifyErrors.current.code ?? null}
          oninput={(next) => {
            verifyErrors.clearField(field.name);
            field.handleChange(next);
          }}
          onblur={field.handleBlur}
        />
      {/snippet}
    </verifyForm.Field>
  </AuthForm>
{:else if flow.step === "reset"}
  <AuthForm
    heading={auth_forgot_new_heading()}
    subheading={auth_forgot_new_subheading()}
    submitLabel={auth_forgot_reset_submit()}
    pending={flow.pending}
    serverError={flow.genericError}
    onsubmit={() => resetForm.handleSubmit()}
  >
    <resetForm.Field name="password">
      {#snippet children(field)}
        <PasswordInput
          id="fp-password"
          name={field.name}
          label={auth_forgot_new_password()}
          autocomplete="new-password"
          minlength={12}
          value={field.state.value}
          error={fieldError(field.state.meta.errors) ?? resetErrors.current.password ?? null}
          oninput={(next) => {
            resetErrors.clearField(field.name);
            field.handleChange(next);
          }}
          onblur={field.handleBlur}
        />
      {/snippet}
    </resetForm.Field>
    <resetForm.Field name="confirm_password">
      {#snippet children(field)}
        <PasswordInput
          id="fp-confirm"
          name={field.name}
          label={auth_forgot_confirm_new_password()}
          autocomplete="new-password"
          minlength={12}
          value={field.state.value}
          error={fieldError(field.state.meta.errors) ??
            resetErrors.current.confirm_password ??
            null}
          oninput={(next) => {
            resetErrors.clearField(field.name);
            field.handleChange(next);
          }}
          onblur={field.handleBlur}
        />
      {/snippet}
    </resetForm.Field>
  </AuthForm>
{:else}
  <AuthForm
    heading={auth_forgot_done_heading()}
    subheading={auth_forgot_done_body()}
    submitLabel={auth_back_to_sign_in()}
    onsubmit={async () => {
      await goto("/login");
    }}
  />
{/if}
