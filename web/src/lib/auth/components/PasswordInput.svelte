<script lang="ts">
  import LockIcon from "phosphor-svelte/lib/LockIcon";
  import EyeIcon from "phosphor-svelte/lib/EyeIcon";
  import EyeSlashIcon from "phosphor-svelte/lib/EyeSlashIcon";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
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
  const toggleLabel = $derived(visible ? copy.hidePasswordAria : copy.showPasswordAria);
  const toggleAria = $derived(`${toggleLabel} — ${label}`);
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
    <TooltipProvider>
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <button
              {...props}
              type="button"
              aria-label={toggleAria}
              aria-controls={id}
              class="inline-flex size-7 items-center justify-center rounded-control-inner text-muted-foreground transition-colors hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
              onclick={() => (visible = !visible)}
            >
              {#if visible}
                <EyeIcon weight="fill" size={16} aria-hidden="true" />
              {:else}
                <EyeSlashIcon weight="fill" size={16} aria-hidden="true" />
              {/if}
            </button>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{toggleLabel}</TooltipContent>
      </Tooltip>
    </TooltipProvider>
  {/snippet}
</AuthField>
