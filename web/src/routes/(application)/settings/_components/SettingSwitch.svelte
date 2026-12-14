<script lang="ts">
  import { cn } from "#lib/utils.js";

  let {
    id,
    checked,
    disabled = false,
    ariaLabel,
    onToggle,
    class: className = "",
  }: {
    id?: string;
    checked: boolean;
    disabled?: boolean;
    ariaLabel?: string;
    onToggle: () => void;
    class?: string;
  } = $props();
</script>

<button
  {id}
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={ariaLabel}
  {disabled}
  onclick={onToggle}
  class={cn(
    "relative inline-flex h-6 w-12 shrink-0 cursor-pointer items-center rounded-pill p-1 transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:cursor-not-allowed disabled:opacity-50",
    checked
      ? "bg-primary ring-1 ring-inset ring-primary"
      : "bg-transparent ring-1 ring-inset ring-border-strong hover:ring-foreground/40",
    className,
  )}
>
  <span
    aria-hidden="true"
    class={cn(
      "pointer-events-none block size-4 rounded-pill transition-transform duration-150",
      checked
        ? "translate-x-6 bg-primary-foreground rtl:-translate-x-6"
        : "translate-x-0 bg-muted-foreground",
    )}
  ></span>
</button>
