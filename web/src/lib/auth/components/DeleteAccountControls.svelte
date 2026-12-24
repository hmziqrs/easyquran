<script lang="ts">
  import { goto } from "$app/navigation";
  import { toast } from "svelte-sonner";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { Input } from "@hmziqrs/brand-svelte/ui/input";
  import { Label } from "@hmziqrs/brand-svelte/ui/label";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { accountClient, isErasurePending } from "#lib/auth/account-client.js";
  import { purgeAccountLocalData } from "#lib/auth/account-purge.js";
  import { createLogoutFlow } from "#lib/auth/flows.svelte.js";
  import { isFreshAuthenticationRequired } from "#lib/auth/fresh-auth-client.js";
  import { getAccountCopy } from "#lib/i18n/account-copy.js";
  import { downloadExportFile } from "#lib/storage/data-export.js";

  const copy = getAccountCopy();
  const logout = createLogoutFlow();

  let typed = $state("");
  let pending = $state(false);
  let error = $state<string | null>(null);

  async function remove(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (pending) return;
    const email = authState.user?.email ?? "";
    const userId = authState.user?.id ?? null;
    if (typed.trim().toLowerCase() !== email.trim().toLowerCase()) {
      error = copy.deleteMismatch;
      return;
    }
    pending = true;
    error = null;
    try {
      const res = await accountClient.deleteAccount(typed.trim());
      const unfinished = isErasurePending(res.error);
      if (res.status === "ok" || unfinished) {
        typed = "";
        if (unfinished) toast(copy.deletePending);
        else toast.success(copy.deleteDone);
        await logout.run();
        // why: logout hooks can write account-keyed state, so local purge must run after logout.
        if (userId !== null) await purgeAccountLocalData(userId);
        await goto("/");
        return;
      }
      error = isFreshAuthenticationRequired(res.error) ? copy.deleteFreshAuth : copy.genericError;
    } catch {
      error = copy.genericError;
    } finally {
      pending = false;
    }
  }
</script>

<section class="flex flex-col gap-4 rounded-card border border-border bg-transparent p-6">
  <div class="flex flex-col gap-1">
    <h2 class="text-lg font-medium">{copy.deleteHeading}</h2>
    <p class="text-sm text-muted-foreground">{copy.deleteDescription}</p>
  </div>
  <div class="flex flex-col gap-2">
    <p class="text-sm text-muted-foreground">{copy.deleteExportHint}</p>
    <Button
      variant="secondary"
      class="h-9 min-h-0 self-start rounded-control border border-border bg-transparent px-4 text-sm font-medium text-foreground hover:border-border-strong hover:bg-brand/5"
      onclick={() => downloadExportFile()}
    >
      {copy.deleteExport}
    </Button>
  </div>
  <form class="flex flex-col gap-3" onsubmit={remove}>
    <div class="flex flex-col gap-2">
      <Label for="delete-account-email">{copy.deleteFieldEmail}</Label>
      <Input
        id="delete-account-email"
        type="email"
        autocomplete="off"
        maxlength={320}
        required
        class="h-9 rounded-control bg-background px-3 text-sm"
        bind:value={typed}
        disabled={pending}
      />
    </div>
    <Button
      type="submit"
      variant="secondary"
      class="h-9 min-h-0 self-start rounded-control border border-destructive/30 bg-transparent px-4 text-sm font-medium text-destructive hover:border-destructive hover:bg-destructive/5"
      disabled={pending}
    >
      {pending ? copy.deleteDeleting : copy.deleteSubmit}
    </Button>
  </form>
  {#if error}
    <p role="alert" aria-live="assertive" class="text-sm text-destructive">{error}</p>
  {/if}
</section>
