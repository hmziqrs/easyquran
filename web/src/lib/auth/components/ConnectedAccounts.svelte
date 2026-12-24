<script lang="ts">
  import { freshAuthRequired, isFreshAuthenticationRequired } from "#lib/auth/fresh-auth-client.js";
  import { tick } from "svelte";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import {
    accountClient,
    canUnlinkIdentity,
    identityProviderLabel,
    type AccountClient,
    type AccountResult,
    type IdentityProvider,
    type IdentitySummary,
  } from "#lib/auth/account-client.js";
  import { genericTryAgain, isVerifiedOnlyError } from "#lib/auth/auth-copy.js";
  import { rememberLinkProvider } from "#lib/auth/link-attempt.js";
  import { getAuthCopy } from "#lib/i18n/auth-copy.js";

  interface Props {
    client?: AccountClient;
    navigate?: (url: string) => void;
    onAnonymous?: () => void | Promise<void>;
    refreshKey?: string;
  }

  function defaultNavigate(url: string): void {
    window.location.assign(url);
  }

  let {
    client = accountClient,
    navigate = defaultNavigate,
    onAnonymous,
    refreshKey,
  }: Props = $props();

  const copy = getAuthCopy();

  let root = $state<HTMLElement | null>(null);
  let confirmButton = $state<HTMLElement | null>(null);
  let summary = $state<IdentitySummary | null>(null);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let pendingProvider = $state<IdentityProvider | null>(null);
  let confirmingProvider = $state<IdentityProvider | null>(null);
  let unlinkError = $state<string | null>(null);
  let lastRefreshKey: string | undefined;
  let refreshKeySeen = false;
  let loadSeq = 0;

  const canUnlink = $derived(summary ? canUnlinkIdentity(summary) : false);
  const linkableProviders = $derived.by((): IdentityProvider[] => {
    if (!summary) return [];
    const linked = new Set(summary.identities.map((identity) => identity.provider));
    return summary.linkableProviders.filter((provider) => !linked.has(provider));
  });

  $effect(() => {
    const key = refreshKey;
    if (refreshKeySeen && key === lastRefreshKey) return;
    refreshKeySeen = true;
    lastRefreshKey = key;
    void load();
  });

  async function load(): Promise<void> {
    const seq = ++loadSeq;
    loading = true;
    loadError = null;
    let res: AccountResult<IdentitySummary> | null = null;
    try {
      res = await client.getIdentities();
    } catch {
      res = null;
    } finally {
      if (seq === loadSeq) loading = false;
    }
    if (seq !== loadSeq) return;
    if (res === null) {
      loadError = genericTryAgain();
      return;
    }
    if (res.status === "ok" && res.data) {
      summary = res.data;
      return;
    }
    if (res.status === "anonymous") {
      if (onAnonymous) {
        await onAnonymous();
        return;
      }
      loadError = copy.connectedSessionExpiredError;
      return;
    }
    loadError = genericTryAgain();
  }

  async function link(provider: IdentityProvider): Promise<void> {
    if (pendingProvider) return;
    pendingProvider = provider;
    unlinkError = null;
    try {
      const result = await client.startIdentityLink(provider);
      if (result.status === "ok" && result.data) {
        rememberLinkProvider(provider);
        navigate(result.data);
      } else if (result.status === "anonymous" && onAnonymous) {
        await onAnonymous();
      } else if (isFreshAuthenticationRequired(result.error)) {
        unlinkError = freshAuthRequired();
      } else if (isVerifiedOnlyError(result.error)) {
        unlinkError = copy.connectedVerifyEmailError;
      } else {
        unlinkError = genericTryAgain();
      }
    } catch {
      unlinkError = genericTryAgain();
    } finally {
      pendingProvider = null;
    }
  }

  async function unlink(provider: IdentityProvider): Promise<void> {
    if (pendingProvider) return;
    pendingProvider = provider;
    unlinkError = null;
    let res: AccountResult<IdentitySummary> | null = null;
    try {
      res = await client.unlinkIdentity(provider);
    } catch {
      res = null;
    } finally {
      pendingProvider = null;
      confirmingProvider = null;
    }
    if (res === null) {
      await tick();
      focusUnlinkButton(provider);
      unlinkError = copy.connectedUnlinkError;
      return;
    }
    if (res.status === "ok") {
      if (res.data) {
        loadSeq += 1;
        loading = false;
        loadError = null;
        summary = res.data;
      } else await load();
      return;
    }
    await tick();
    focusUnlinkButton(provider);
    if (res.status === "anonymous") {
      if (onAnonymous) {
        await onAnonymous();
        return;
      }
      unlinkError = copy.connectedSessionExpiredError;
      return;
    }
    unlinkError = isFreshAuthenticationRequired(res.error) ? freshAuthRequired() : res.error?.message ?? copy.connectedUnlinkError;
  }

  async function openConfirm(provider: IdentityProvider): Promise<void> {
    confirmingProvider = provider;
    await tick();
    confirmButton?.focus();
  }

  async function cancelConfirm(): Promise<void> {
    const provider = confirmingProvider;
    confirmingProvider = null;
    await tick();
    if (provider === null) return;
    focusUnlinkButton(provider);
  }

  function focusUnlinkButton(provider: IdentityProvider): void {
    const el = root?.querySelector<HTMLButtonElement>(`[data-unlink-provider="${provider}"]`);
    el?.focus();
  }

  function linkedOn(createdAt: string): string {
    const date = new Date(createdAt);
    if (Number.isNaN(date.getTime())) return createdAt;
    return new Intl.DateTimeFormat(copy.locale, { dateStyle: "medium" }).format(date);
  }
</script>

<section bind:this={root} class="flex flex-col gap-4">
  <div class="flex flex-col gap-1">
    <h2 class="text-lg font-medium">{copy.connectedAccountsHeading}</h2>
    <p class="text-sm text-muted-foreground">{copy.connectedAccountsDescription}</p>
  </div>

  {#if loadError}
    <p role="alert" aria-live="assertive" class="text-sm text-destructive">{loadError}</p>
    <Button
      variant="ghost"
      class="h-9 min-h-0 self-start rounded-control bg-transparent px-3 text-sm text-muted-foreground hover:bg-brand/5 hover:text-foreground"
      onclick={() => void load()}
    >
      {copy.connectedRetry}
    </Button>
  {:else if loading && !summary}
    <p class="text-sm text-muted-foreground" role="status" aria-live="polite">
      {copy.connectedLoading}
    </p>
  {:else if summary}
    {#if summary.identities.length > 0}
      <ul class="flex flex-col gap-2">
        {#each summary.identities as identity (identity.provider)}
          <li
            class="flex flex-wrap items-center justify-between gap-3 rounded-card border border-border bg-transparent p-4"
          >
            <div class="flex flex-col gap-1">
              <span class="text-sm font-medium">{identityProviderLabel(identity.provider)}</span>
              {#if identity.createdAt}
                <span class="text-xs text-muted-foreground">
                  {copy.connectedLinkedOn(linkedOn(identity.createdAt))}
                </span>
              {/if}
            </div>
            {#if confirmingProvider === identity.provider}
              <div class="flex items-center gap-2">
                <Button
                  variant="ghost"
                  class="h-9 min-h-0 rounded-control bg-transparent px-3 text-sm text-destructive hover:bg-destructive/5"
                  bind:ref={confirmButton}
                  aria-label="{copy.connectedUnlinkConfirm} {identityProviderLabel(
                    identity.provider,
                  )}"
                  disabled={pendingProvider !== null}
                  onclick={() => void unlink(identity.provider)}
                >
                  {pendingProvider === identity.provider
                    ? copy.pleaseWait
                    : copy.connectedUnlinkConfirm}
                </Button>
                <Button
                  variant="ghost"
                  class="h-9 min-h-0 rounded-control bg-transparent px-3 text-sm text-muted-foreground hover:bg-brand/5 hover:text-foreground"
                  aria-label="{copy.connectedUnlinkCancel} {identityProviderLabel(identity.provider)}"
                  disabled={pendingProvider !== null}
                  onclick={() => void cancelConfirm()}
                >
                  {copy.connectedUnlinkCancel}
                </Button>
              </div>
            {:else}
              <Button
                variant="ghost"
                class="h-9 min-h-0 rounded-control bg-transparent px-3 text-sm text-muted-foreground hover:bg-brand/5 hover:text-foreground"
                data-unlink-provider={identity.provider}
                aria-label="{copy.connectedUnlink} {identityProviderLabel(identity.provider)}"
                disabled={!canUnlink || pendingProvider !== null}
                onclick={() => void openConfirm(identity.provider)}
              >
                {copy.connectedUnlink}
              </Button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if !canUnlink}
        <p class="text-xs text-muted-foreground">{copy.connectedLastMethodHint}</p>
      {/if}
    {/if}

    {#if unlinkError}
      <p role="alert" aria-live="assertive" class="text-sm text-destructive">{unlinkError}</p>
    {/if}

    {#if linkableProviders.length > 0}
      <div class="flex flex-wrap gap-2">
        {#each linkableProviders as provider (provider)}
          <Button
            variant="secondary"
            class="h-9 min-h-0 rounded-control border border-border bg-transparent px-4 text-sm font-medium text-foreground hover:border-border-strong hover:bg-brand/5"
            disabled={pendingProvider !== null}
            onclick={() => link(provider)}
          >
            {copy.connectedLinkProvider(identityProviderLabel(provider))}
          </Button>
        {/each}
      </div>
    {/if}
  {/if}
</section>
