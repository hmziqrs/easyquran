<script lang="ts">
  import LockIcon from "phosphor-svelte/lib/LockIcon";
  import EyeIcon from "phosphor-svelte/lib/EyeIcon";
  import EyeSlashIcon from "phosphor-svelte/lib/EyeSlashIcon";
  import AuthField from "./AuthField.svelte";
  import { getAuthCopy } from "#lib/i18n/auth-copy.js";

  const copy = getAuthCopy();

  type Props = {
    id: string;
    name?: string;
    label: string;
    value: string;
    autocomplete?: string;
    placeholder?: string;
    hint?: string;
    error?: string | null;
    minlength?: number;
    oninput?: (value: string) => void;
    onblur?: () => void;
  };

  let {
    id,
    name,
    label,
    value,
    autocomplete = "current-password",
    placeholder,
    hint,
    error = null,
    minlength,
    oninput,
    onblur,
  }: Props = $props();

  let visible = $state(false);
  let type = $derived(visible ? "text" : "password");
  // Field-scoped name: both register fields render this toggle, so the bare
  // "Show password" is ambiguous between Password and Confirm password. The
  // toggle controls exactly its own field's input (same id).
  const toggleAria = $derived(
    `${visible ? copy.hidePasswordAria : copy.showPasswordAria} — ${label}`,
  );
</script>

<AuthField
  {id}
  {name}
  {label}
  {type}
  {autocomplete}
  {placeholder}
  {minlength}
  {hint}
  {value}
  {error}
  {oninput}
  {onblur}
>
  {#snippet leadingIcon()}
    <LockIcon weight="fill" size={16} aria-hidden="true" />
  {/snippet}
  {#snippet trailing()}
    <button
      type="button"
      aria-label={toggleAria}
      aria-controls={id}
      class="inline-flex h-8 w-8 items-center justify-center rounded-pill text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      onclick={() => (visible = !visible)}
    >
      {#if visible}
        <EyeIcon weight="fill" size={16} aria-hidden="true" />
      {:else}
        <EyeSlashIcon weight="fill" size={16} aria-hidden="true" />
      {/if}
    </button>
  {/snippet}
</AuthField>
