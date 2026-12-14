<script lang="ts">
  import {
    auth_field_authentication_code,
    auth_two_fa_backup_warning,
    auth_two_fa_confirm_enable,
    auth_two_fa_disable,
    auth_two_fa_disable_hint,
    auth_two_fa_disabling,
    auth_two_fa_off_body,
    auth_two_fa_off_heading,
    auth_two_fa_on_body,
    auth_two_fa_on_heading,
    auth_two_fa_secret_label,
    auth_two_fa_set_up,
    auth_two_fa_setup_body,
    auth_two_fa_setup_heading,
    auth_two_fa_show_backup,
    auth_two_fa_starting,
    auth_two_fa_verify_body,
    auth_two_fa_verify_heading,
    auth_two_fa_verifying,
  } from "#lib/i18n/m/auth.js";
  import { createForm, revalidateLogic } from "@tanstack/svelte-form";
  import { Button } from "#lib/components/ui/button/index.js";
  import AuthField from "#lib/auth/components/AuthField.svelte";
  import { createTwoFactorFlow } from "#lib/auth/flows.svelte.js";
  import {
    dynamicValidator,
    fieldError,
    ServerFieldErrors,
  } from "#lib/auth/form-validation.svelte.js";
  import { twoFactorDisableSchema, twoFactorVerifySchema } from "#lib/auth/schemas.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { verifyEmailNext } from "#lib/auth/auth-copy.js";

  const flow = createTwoFactorFlow();

  const verifyErrors = new ServerFieldErrors();
  const disableErrors = new ServerFieldErrors();

  const verifyForm = createForm(() => ({
    defaultValues: { code: flow.verifyCode },
    validationLogic: revalidateLogic({ mode: "submit", modeAfterSubmission: "change" }),
    validators: { onDynamic: dynamicValidator(twoFactorVerifySchema()) },
    onSubmit: async ({ value }) => {
      verifyErrors.clearAll();
      flow.verifyCode = value.code.trim();
      const ok = await flow.verify();
      if (!ok) verifyErrors.adopt(flow.fieldErrors);
    },
  }));

  const disableForm = createForm(() => ({
    defaultValues: { code: flow.disableCode },
    validationLogic: revalidateLogic({ mode: "submit", modeAfterSubmission: "change" }),
    validators: { onDynamic: dynamicValidator(twoFactorDisableSchema()) },
    onSubmit: async ({ value }) => {
      disableErrors.clearAll();
      flow.disableCode = value.code.trim();
      const ok = await flow.disable();
      if (ok) {
        disableForm.reset();
        return;
      }
      disableErrors.adopt(flow.fieldErrors);
    },
  }));

  const twoFactorEnabled = $derived(authState.user?.two_fa_enabled === true);
  const verified = $derived(authState.user?.is_verified === true);
  const showSetupCta = $derived(verified && !twoFactorEnabled && flow.step === "idle");
  const showVerifyPanel = $derived(flow.step === "verify");
  const showEnabledPanel = $derived(flow.step === "enabled" || (twoFactorEnabled && flow.step === "idle"));
  const showDisabledNotice = $derived(flow.step === "disabled");
</script>

{#if !verified}
  <p class="text-sm text-muted-foreground">{verifyEmailNext()}</p>
{:else if showVerifyPanel && flow.setupData}
  <section class="flex flex-col gap-4 rounded-card border border-border bg-transparent p-6">
    <div class="flex flex-col gap-1">
      <h3 class="text-base font-medium">{auth_two_fa_verify_heading()}</h3>
      <p class="text-sm text-muted-foreground">
        {auth_two_fa_verify_body()}
      </p>
    </div>
    <div class="flex flex-col gap-1">
      <span class="text-xs font-medium text-muted-foreground">{auth_two_fa_secret_label()}</span>
      <code class="break-all rounded-control border border-border bg-background px-3 py-2 font-mono text-sm">{flow.setupData.secret}</code>
    </div>
    {#if flow.setupData.backupCodes.length > 0}
      <div class="flex flex-col gap-2">
        <p class="text-xs font-medium text-muted-foreground">
          {auth_two_fa_backup_warning()}
        </p>
        <details class="flex flex-col gap-2">
          <summary class="cursor-pointer text-sm font-medium text-muted-foreground">{auth_two_fa_show_backup()}</summary>
          <ul class="grid grid-cols-2 gap-1 font-mono text-sm">
            {#each flow.setupData.backupCodes as code (code)}
              <li>{code}</li>
            {/each}
          </ul>
        </details>
      </div>
    {/if}
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void verifyForm.handleSubmit();
      }}
      class="flex flex-col gap-2"
      novalidate
    >
      <verifyForm.Field name="code">
        {#snippet children(field)}
          <AuthField
            id="twofa-code"
            name={field.name}
            label={auth_field_authentication_code()}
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
      {#if flow.genericError}
        <span role="alert" class="text-xs text-destructive">{flow.genericError}</span>
      {/if}
      <Button
        type="submit"
        variant="accent"
        class="h-9 min-h-0 self-start rounded-control bg-brand px-4 text-sm font-medium text-on-brand hover:bg-brand/90"
        disabled={flow.pending}
      >
        {flow.pending ? auth_two_fa_verifying() : auth_two_fa_confirm_enable()}
      </Button>
    </form>
  </section>
{:else if showSetupCta}
  <section class="flex flex-col gap-3">
    <div class="flex flex-col gap-1">
      <h3 class="text-base font-medium">{auth_two_fa_setup_heading()}</h3>
      <p class="text-sm text-muted-foreground">{auth_two_fa_setup_body()}</p>
    </div>
    {#if flow.genericError}
      <p role="alert" class="text-sm text-destructive">{flow.genericError}</p>
    {/if}
    <Button
      variant="accent"
      class="h-9 min-h-0 self-start rounded-control bg-brand px-4 text-sm font-medium text-on-brand hover:bg-brand/90"
      disabled={flow.pending}
      onclick={() => flow.setup()}
    >
      {flow.pending ? auth_two_fa_starting() : auth_two_fa_set_up()}
    </Button>
  </section>
{:else if showEnabledPanel}
  <section class="flex flex-col gap-3">
    <div class="flex flex-col gap-1">
      <h3 class="text-base font-medium">{auth_two_fa_on_heading()}</h3>
      <p class="text-sm text-muted-foreground">
        {auth_two_fa_on_body()}
      </p>
    </div>
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void disableForm.handleSubmit();
      }}
      class="flex flex-col gap-2"
      novalidate
    >
      <disableForm.Field name="code">
        {#snippet children(field)}
          <AuthField
            id="twofa-disable-code"
            name={field.name}
            label={auth_field_authentication_code()}
            autocomplete="one-time-code"
            maxlength={64}
            hint={auth_two_fa_disable_hint()}
            value={field.state.value}
            error={fieldError(field.state.meta.errors) ?? disableErrors.current.code ?? null}
            oninput={(next) => {
              disableErrors.clearField(field.name);
              field.handleChange(next);
            }}
            onblur={field.handleBlur}
          />
        {/snippet}
      </disableForm.Field>
      {#if flow.genericError}
        <span role="alert" class="text-xs text-destructive">{flow.genericError}</span>
      {/if}
      <Button
        type="submit"
        variant="ghost"
        class="h-9 min-h-0 self-start rounded-control bg-transparent px-3 text-sm text-muted-foreground hover:bg-brand/5 hover:text-foreground"
        disabled={flow.pending}
      >
        {flow.pending ? auth_two_fa_disabling() : auth_two_fa_disable()}
      </Button>
    </form>
  </section>
{:else if showDisabledNotice}
  <section class="flex flex-col gap-3">
    <div class="flex flex-col gap-1">
      <h3 class="text-base font-medium">{auth_two_fa_off_heading()}</h3>
      <p class="text-sm text-muted-foreground">{auth_two_fa_off_body()}</p>
    </div>
    {#if flow.genericError}
      <p role="alert" class="text-sm text-destructive">{flow.genericError}</p>
    {/if}
    <Button
      variant="accent"
      class="h-9 min-h-0 self-start rounded-control bg-brand px-4 text-sm font-medium text-on-brand hover:bg-brand/90"
      disabled={flow.pending}
      onclick={() => flow.setup()}
    >
      {flow.pending ? auth_two_fa_starting() : auth_two_fa_set_up()}
    </Button>
  </section>
{/if}
