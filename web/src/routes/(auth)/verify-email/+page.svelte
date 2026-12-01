<script lang="ts">
  import {
    auth_sign_in_again,
    auth_verify_already_body,
    auth_verify_already_heading,
    auth_verify_code_label,
    auth_verify_continue_to_reader,
    auth_verify_done_body,
    auth_verify_done_heading,
    auth_verify_go_to_reader,
    auth_verify_heading,
    auth_verify_resend,
    auth_verify_sending,
    auth_verify_subheading,
    auth_verify_submit,
    auth_verify_switch_prompt,
  } from "#lib/i18n/m/auth.js";
  import { goto } from "$app/navigation";
  import { createForm, revalidateLogic } from "@tanstack/svelte-form";
  import AuthForm from "#lib/auth/components/AuthForm.svelte";
  import AuthField from "#lib/auth/components/AuthField.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { createLogoutFlow, createVerifyEmailFlow } from "#lib/auth/flows.svelte.js";
  import {
    dynamicValidator,
    fieldError,
    ServerFieldErrors,
  } from "#lib/auth/form-validation.svelte.js";
  import { verifyEmailSchema } from "#lib/auth/schemas.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { verifyEmailNext } from "#lib/auth/auth-copy.js";

  const flow = createVerifyEmailFlow();
  const logout = createLogoutFlow();
  const serverErrors = new ServerFieldErrors();

  const alreadyVerified = $derived(authState.user?.is_verified === true || flow.alreadyVerified);

  const form = createForm(() => ({
    defaultValues: { code: flow.code },
    validationLogic: revalidateLogic({ mode: "submit", modeAfterSubmission: "change" }),
    validators: { onDynamic: dynamicValidator(verifyEmailSchema()) },
    onSubmit: async ({ value }) => {
      serverErrors.clearAll();
      flow.code = value.code.trim();
      const ok = await flow.verify();
      if (!ok) {
        serverErrors.adopt(flow.fieldErrors);
        return;
      }
      await goto("/surah");
    },
  }));

  async function switchAccount(): Promise<void> {
    const loggedOut = await logout.run();
    if (!loggedOut) return;
    await goto("/login");
  }
</script>

{#if alreadyVerified && !flow.verified}
  <AuthForm
    heading={auth_verify_already_heading()}
    subheading={auth_verify_already_body()}
    submitLabel={auth_verify_go_to_reader()}
    onsubmit={async () => {
      await goto("/surah");
    }}
  />
{:else if flow.verified}
  <AuthForm
    heading={auth_verify_done_heading()}
    subheading={auth_verify_done_body()}
    submitLabel={auth_verify_continue_to_reader()}
    onsubmit={async () => {
      await goto("/surah");
    }}
  />
{:else}
  <AuthForm
    heading={auth_verify_heading()}
    subheading={auth_verify_subheading()}
    submitLabel={auth_verify_submit()}
    pending={flow.pending}
    serverError={flow.genericError ?? logout.genericError}
    successNotice={flow.successMessage}
    onsubmit={() => form.handleSubmit()}
  >
    <form.Field name="code">
      {#snippet children(field)}
        <AuthField
          id="ve-code"
          name={field.name}
          label={auth_verify_code_label()}
          inputmode="numeric"
          autocomplete="one-time-code"
          maxlength={8}
          value={field.state.value}
          error={fieldError(field.state.meta.errors) ?? serverErrors.current.code ?? null}
          oninput={(next) => {
            serverErrors.clearField(field.name);
            field.handleChange(next);
          }}
          onblur={field.handleBlur}
        />
      {/snippet}
    </form.Field>
    <div class="flex items-center justify-between gap-3">
      <Button
        type="button"
        variant="quiet"
        size="sm"
        disabled={flow.resendPending}
        onclick={() => flow.resend()}
      >
        {flow.resendPending ? auth_verify_sending() : auth_verify_resend()}
      </Button>
      <span class="text-xs text-fg-3">{verifyEmailNext()}</span>
    </div>
    {#snippet footer()}
      <span>
        {auth_verify_switch_prompt()}
        <button
          type="button"
          class="text-accent hover:underline"
          disabled={logout.pending}
          onclick={() => void switchAccount()}
        >
          {auth_sign_in_again()}
        </button>
      </span>
    {/snippet}
  </AuthForm>
{/if}
