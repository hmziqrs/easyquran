<script lang="ts">
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { Card } from "@hmziqrs/brand-svelte/ui/card";
  import { Input } from "@hmziqrs/brand-svelte/ui/input";
  import { Label } from "@hmziqrs/brand-svelte/ui/label";
  import { accountClient } from "#lib/auth/account-client.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { forgetDeviceIdFor } from "#lib/device/identity.js";
  import { getAccountCopy } from "#lib/i18n/account-copy.js";

  const copy = getAccountCopy();

  let dateOfBirth = $state("");
  let pending = $state(false);
  let error = $state<string | null>(null);
  let alreadyDeclared = $state(false);
  let done = $state(false);

  const showPrompt = $derived(
    authState.user !== null &&
      authState.user.age_declared !== true &&
      !alreadyDeclared &&
      !done,
  );

  async function submit(): Promise<void> {
    if (pending) return;
    if (!/^\d{4}-\d{2}-\d{2}$/u.test(dateOfBirth)) {
      error = copy.ageInvalid;
      return;
    }
    pending = true;
    error = null;
    const res = await accountClient.declareAge(dateOfBirth).catch(() => null);
    pending = false;
    if (res === null) {
      error = copy.genericError;
      return;
    }
    dateOfBirth = "";
    if (res.status === "ok" && res.data) {
      const profile = res.data;
      authState.setUser(profile);
      done = true;
      // why: a minor's device id must stay memory-only, so reloading resets every sync store without the persisted id.
      if (profile.is_minor === true) {
        forgetDeviceIdFor(String(profile.id));
        location.reload();
      }
      return;
    }
    if (res.httpStatus === 409) {
      alreadyDeclared = true;
      return;
    }
    error = res.httpStatus === 400 ? copy.ageInvalid : copy.genericError;
  }
</script>

{#if showPrompt || done}
  <section class="flex flex-col gap-4" aria-labelledby="account-age-heading">
    <h2 id="account-age-heading" class="text-lg font-medium">{copy.ageHeading}</h2>
    {#if done}
      <p role="status" aria-live="polite" class="text-sm text-brand-ink">{copy.ageDone}</p>
    {:else}
      <Card class="gap-3 rounded-card border border-border bg-transparent p-6 ring-0">
        <p class="text-sm text-muted-foreground">{copy.ageDescription}</p>
        <form
          class="flex flex-col gap-3"
          onsubmit={(event: SubmitEvent) => {
            event.preventDefault();
            void submit();
          }}
        >
          <div class="flex flex-col gap-2">
            <Label for="account-age-dob">{copy.ageField}</Label>
            <Input
              id="account-age-dob"
              type="date"
              autocomplete="bday"
              class="h-9 rounded-control bg-background px-3 text-sm"
              bind:value={dateOfBirth}
              disabled={pending}
              required
            />
          </div>
          {#if error}
            <p role="alert" aria-live="assertive" class="text-sm text-destructive">{error}</p>
          {/if}
          <Button
            variant="primary"
            class="h-9 min-h-0 self-start rounded-control bg-brand px-4 text-sm font-medium text-on-brand hover:bg-brand/90"
            type="submit"
            disabled={pending}
          >
            {pending ? copy.ageSaving : copy.ageSubmit}
          </Button>
        </form>
      </Card>
    {/if}
  </section>
{:else if alreadyDeclared}
  <p role="status" aria-live="polite" class="text-sm text-muted-foreground">{copy.ageAlready}</p>
{/if}
