<script lang="ts">
  import { goto } from "$app/navigation";
  import { Button } from "#lib/components/ui/button/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
  import KeyIcon from "phosphor-svelte/lib/KeyIcon";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { createOAuthFlows } from "#lib/auth/flows.svelte.js";
  import { createPasskeyFlow } from "#lib/auth/passkey-flow.svelte.js";
  import type { OAuthFlow, OAuthProvider } from "#lib/auth/oauth-flow.svelte.js";
  import { currentAppReturnPath } from "#lib/auth/return-target.js";
  import OAuthIcon from "./OAuthIcon.svelte";
  import { getAuthCopy } from "#lib/i18n/auth-copy.js";

  const copy = getAuthCopy();

  type Props = {
    onPasskeySuccess?: () => void | Promise<void>;
    flows?: Record<OAuthProvider, OAuthFlow>;
  };

  let { onPasskeySuccess, flows }: Props = $props();

  const oauth = $derived(flows ?? createOAuthFlows());
  const passkey = createPasskeyFlow();

  const providers: ReadonlyArray<{ id: OAuthProvider; label: string }> = [
    { id: "google", label: "Google" },
    { id: "github", label: "GitHub" },
    { id: "discord", label: "Discord" },
  ];

  const oauthPending = $derived(providers.some((p) => oauth[p.id].pending));
  const socialPending = $derived(oauthPending || passkey.pending);
  const oauthErrorCode = $derived(
    providers.map((p) => oauth[p.id].lastErrorCode).find((c) => c !== null) ?? null,
  );
  const socialError = $derived(
    oauthErrorCode ? copy.oauthError : passkey.genericError,
  );

  async function begin(provider: OAuthProvider): Promise<void> {
    const target = currentAppReturnPath() ?? undefined;
    if (provider !== "google") {
      await oauth[provider].begin(target);
      return;
    }
    const outcome = await oauth.google.beginPopup(target);
    if (outcome === "completed") {
      authModal.close();
      await goto(`/auth/${provider}/success`);
      return;
    }
    if (outcome === "in_flight") return;
    await oauth.google.begin(target);
  }

  async function passkeyLogin(): Promise<void> {
    const ok = await passkey.login();
    if (passkey.twoFaPending) {
      authModal.close();
      await goto("/auth/passkey/totp");
      return;
    }
    if (!ok) return;
    await onPasskeySuccess?.();
  }
</script>

<section aria-label={copy.moreSignInOptionsAria} class="flex flex-col gap-3">
  <div class="flex items-center gap-3" aria-hidden="true">
    <span class="h-px flex-1 bg-border-strong"></span>
    <span class="eyebrow">{copy.orContinueWith}</span>
    <span class="h-px flex-1 bg-border-strong"></span>
  </div>

  {#if socialError}
    <p role="alert" aria-live="assertive" class="text-center text-sm text-destructive">
      {socialError}
    </p>
  {/if}

  <TooltipProvider>
    <div class="grid grid-cols-3 gap-2">
      {#each providers as p (p.id)}
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <Button
                {...props}
                type="button"
                variant="ghost"
                class="h-9 min-h-0 rounded-control border border-border bg-transparent px-3 hover:border-border-strong hover:bg-brand/5"
                aria-label={copy.continueWithProvider(p.label)}
                disabled={socialPending}
                onclick={() => begin(p.id)}
              >
                <OAuthIcon
                  provider={p.id}
                  size={18}
                  class="mx-auto transition-opacity {oauth[p.id].pending ? 'opacity-40' : ''}"
                />
              </Button>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{copy.continueWithProvider(p.label)}</TooltipContent>
        </Tooltip>
      {/each}
    </div>
  </TooltipProvider>
  {#if passkey.supported}
    <Button
      type="button"
      variant="ghost"
      class="h-9 min-h-0 w-full rounded-control border border-border bg-transparent px-4 text-sm font-medium text-foreground hover:border-border-strong hover:bg-brand/5"
      disabled={socialPending}
      onclick={passkeyLogin}
    >
      <KeyIcon weight="fill" size={16} aria-hidden="true" />
      <span>{passkey.pending ? copy.pleaseWait : copy.continueWithPasskey}</span>
    </Button>
  {/if}
</section>
