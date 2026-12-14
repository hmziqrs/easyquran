<script lang="ts">
  import {
    auth_fresh_body,
    auth_fresh_check,
    auth_fresh_check_failed,
    auth_fresh_code_label,
    auth_fresh_confirm,
    auth_fresh_confirm_failed,
    auth_fresh_confirm_with,
    auth_fresh_confirming,
    auth_fresh_current_password,
    auth_fresh_heading,
    auth_fresh_provider_failed,
    auth_fresh_provider_hint,
    auth_fresh_ready,
    auth_fresh_sign_in_again_body,
    auth_sign_in_again,
  } from "#lib/i18n/m/auth.js";
  import { goto } from "$app/navigation";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Label } from "#lib/components/ui/label/index.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { accountClient, identityProviderLabel, isIdentityProvider, type IdentityProvider } from "#lib/auth/account-client.js";
  import { createLogoutFlow } from "#lib/auth/flows.svelte.js";
  import { freshAuthClient, type FreshAuthStatus } from "#lib/auth/fresh-auth-client.js";

  let status = $state<FreshAuthStatus | null>(null);
  let providers = $state<IdentityProvider[]>([]);
  let password = $state("");
  let code = $state("");
  let pending = $state(false);
  let error = $state<string | null>(null);
  let sequence = 0;
  const logout = createLogoutFlow();

  $effect(() => {
    const owner = authState.user?.id;
    sequence += 1;
    status = null;
    providers = [];
    password = "";
    code = "";
    if (owner !== undefined) void refresh();
  });

  async function refresh(): Promise<void> {
    const current = ++sequence;
    error = null;
    try {
      const [next, identities] = await Promise.all([
        freshAuthClient.status(),
        accountClient.getIdentities(),
      ]);
      if (current !== sequence) return;
      status = next;
      const linked = identities.data?.identities.map((identity) => identity.provider) ?? [];
      const legacyProvider = authState.user?.oauth_provider;
      if (linked.length === 0 && legacyProvider && isIdentityProvider(legacyProvider)) {
        providers = [legacyProvider];
      } else {
        providers = linked;
      }
      if (!next) error = auth_fresh_check_failed();
    } catch {
      if (current === sequence) error = auth_fresh_check_failed();
    }
  }

  async function confirm(): Promise<void> {
    if (pending) return;
    const owner = authState.user?.id;
    pending = true;
    error = null;
    try {
      const result = await freshAuthClient.confirm(password, code.trim());
      if (owner !== authState.user?.id) return;
      password = "";
      code = "";
      if (result) {
        error = result;
        return;
      }
      await refresh();
    } catch {
      if (owner === authState.user?.id) error = auth_fresh_confirm_failed();
    } finally {
      pending = false;
    }
  }

  async function providerSignIn(provider: IdentityProvider): Promise<void> {
    const { createOAuthFlow } = await import("#lib/auth/oauth-flow.svelte.js");
    const flow = createOAuthFlow(provider);
    if (!(await flow.begin("/account"))) error = auth_fresh_provider_failed();
  }

  async function signInAgain(): Promise<void> {
    if (await logout.run()) await goto("/login");
  }
</script>

<section class="flex flex-col gap-4 rounded-card border border-border bg-transparent p-6">
  <div class="flex flex-col gap-1">
    <h2 class="text-lg font-medium">{auth_fresh_heading()}</h2>
    <p class="text-sm text-muted-foreground">{auth_fresh_body()}</p>
  </div>
  {#if status?.ready}
    <p role="status" class="text-sm text-brand-ink">{auth_fresh_ready()}</p>
  {/if}
  {#if status?.has_password}
    <form class="flex flex-col gap-3" onsubmit={(event) => { event.preventDefault(); void confirm(); }}>
      <div class="flex flex-col gap-2">
        <Label for="fresh-auth-password">{auth_fresh_current_password()}</Label>
        <Input
          id="fresh-auth-password"
          type="password"
          autocomplete="current-password"
          minlength={12}
          maxlength={256}
          required
          class="h-9 rounded-control bg-background px-3 text-sm"
          bind:value={password}
          disabled={pending}
        />
      </div>
      {#if status.two_fa_enabled}
        <div class="flex flex-col gap-2">
          <Label for="fresh-auth-code">{auth_fresh_code_label()}</Label>
          <Input
            id="fresh-auth-code"
            type="text"
            autocomplete="one-time-code"
            maxlength={64}
            required
            class="h-9 rounded-control bg-background px-3 text-sm"
            bind:value={code}
            disabled={pending}
          />
        </div>
      {/if}
      <Button
        type="submit"
        variant="accent"
        class="h-9 min-h-0 self-start rounded-control bg-brand px-4 text-sm font-medium text-on-brand hover:bg-brand/90"
        disabled={pending}
      >{pending ? auth_fresh_confirming() : auth_fresh_confirm()}</Button>
    </form>
  {/if}
  {#if providers.length > 0}
    <div class="flex flex-wrap gap-2">
      {#each providers as provider (provider)}
        <Button
          variant="secondary"
          class="h-9 min-h-0 rounded-control border border-border bg-transparent px-4 text-sm font-medium text-foreground hover:border-border-strong hover:bg-brand/5"
          disabled={pending}
          onclick={() => providerSignIn(provider)}
        >{auth_fresh_confirm_with({ provider: identityProviderLabel(provider) })}</Button>
      {/each}
    </div>
    <p class="text-xs text-muted-foreground">{auth_fresh_provider_hint()}</p>
  {:else if status && !status.has_password}
    <p class="text-sm text-muted-foreground">{auth_fresh_sign_in_again_body()}</p>
    <Button
      variant="secondary"
      class="h-9 min-h-0 self-start rounded-control border border-border bg-transparent px-4 text-sm font-medium text-foreground hover:border-border-strong hover:bg-brand/5"
      disabled={logout.pending}
      onclick={signInAgain}
    >{auth_sign_in_again()}</Button>
  {/if}
  {#if error}
    <p role="alert" class="text-sm text-destructive">{error}</p>
  {/if}
  <Button
    variant="ghost"
    class="h-9 min-h-0 self-start rounded-control bg-transparent px-3 text-sm text-muted-foreground hover:bg-brand/5 hover:text-foreground"
    disabled={pending}
    onclick={refresh}
  >{auth_fresh_check()}</Button>
</section>
