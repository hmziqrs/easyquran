<script lang="ts">
  import { Dialog as DialogPrimitive } from "bits-ui";
  import {
    Root as Tabs,
    List as TabsList,
    Trigger as TabsTrigger,
    Content as TabsContent,
  } from "#lib/components/ui/tabs/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { createLoginFlow, createRegisterFlow } from "#lib/auth/flows.svelte.js";
  import { postAuthPath } from "#lib/auth/post-auth-path.js";
  import { consumeReturnTarget } from "#lib/auth/return-target.js";
  import { goto } from "$app/navigation";
  import SignInForm from "#lib/auth/components/SignInForm.svelte";
  import RegisterForm from "#lib/auth/components/RegisterForm.svelte";
  import OAuthButtons from "#lib/auth/components/OAuthButtons.svelte";
  import { getAuthCopy } from "#lib/i18n/auth-copy.js";

  const copy = getAuthCopy();

  const loginFlow = createLoginFlow();
  const registerFlow = createRegisterFlow();

  let tab = $state<"login" | "register">("login");

  $effect(() => {
    if (authModal.open) tab = authModal.mode;
  });

  async function onAuthSuccess(): Promise<void> {
    authModal.close();
    const user = authState.user;
    const target = consumeReturnTarget();
    await goto(postAuthPath(user, target));
  }
</script>

<DialogPrimitive.Root bind:open={authModal.open}>
  <DialogPrimitive.Portal>
    <DialogPrimitive.Overlay
      data-slot="auth-overlay"
      class="fixed inset-0 z-50 bg-background/60 backdrop-blur-sm data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=closed]:animate-out data-[state=closed]:fade-out-0"
    />
    <DialogPrimitive.Content
      data-slot="auth-dialog"
      lang={copy.locale}
      dir={copy.direction}
      class="fixed left-1/2 top-1/2 z-50 w-[calc(100vw-2rem)] max-w-[440px] -translate-x-1/2 -translate-y-1/2 overflow-hidden rounded-card border border-border bg-popover outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=closed]:animate-out data-[state=closed]:fade-out-0"
    >
      <DialogPrimitive.Title class="sr-only">{copy.dialogTitle}</DialogPrimitive.Title>
      <DialogPrimitive.Description class="sr-only"
        >{copy.dialogDescription}</DialogPrimitive.Description
      >
      <TooltipProvider>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <DialogPrimitive.Close
                {...props}
                class="absolute end-4 top-4 z-10 inline-flex size-9 items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                aria-label={copy.close}
              >
                <Icon name="x" size={18} />
              </DialogPrimitive.Close>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{copy.close}</TooltipContent>
        </Tooltip>
      </TooltipProvider>
      <div class="max-h-[82vh] overflow-y-auto p-6">
        <Tabs value={tab} onValueChange={(v) => (tab = v as "login" | "register")} class="flex flex-col gap-6">
          <TabsList class="h-9 self-start gap-1 rounded-control border border-border p-1">
            <TabsTrigger
              value="login"
              class="h-full min-h-0 rounded-control-inner border-0 px-3 text-sm font-medium text-muted-foreground hover:bg-transparent hover:text-foreground data-[state=active]:bg-brand/10 data-[state=active]:text-brand-ink data-[state=active]:hover:bg-brand/10 data-[state=active]:hover:text-brand-ink dark:data-[state=active]:bg-brand/20 dark:data-[state=active]:hover:bg-brand/20"
              >{copy.signIn}</TabsTrigger
            >
            <TabsTrigger
              value="register"
              class="h-full min-h-0 rounded-control-inner border-0 px-3 text-sm font-medium text-muted-foreground hover:bg-transparent hover:text-foreground data-[state=active]:bg-brand/10 data-[state=active]:text-brand-ink data-[state=active]:hover:bg-brand/10 data-[state=active]:hover:text-brand-ink dark:data-[state=active]:bg-brand/20 dark:data-[state=active]:hover:bg-brand/20"
              >{copy.createAccount}</TabsTrigger
            >
          </TabsList>
          <TabsContent value="login">
            <SignInForm flow={loginFlow} variant="modal" onsuccess={onAuthSuccess} />
          </TabsContent>
          <TabsContent value="register">
            <RegisterForm flow={registerFlow} variant="modal" onsuccess={onAuthSuccess} />
          </TabsContent>
        </Tabs>
        <div class="mt-6">
          <OAuthButtons onPasskeySuccess={onAuthSuccess} />
        </div>
      </div>
    </DialogPrimitive.Content>
  </DialogPrimitive.Portal>
</DialogPrimitive.Root>
