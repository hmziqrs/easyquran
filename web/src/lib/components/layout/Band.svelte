<script lang="ts">
  import { cn } from "#lib/utils.js";
  import type { HTMLAttributes } from "svelte/elements";
  import type { Snippet } from "svelte";

  type Tone = "page" | "panel" | "accent" | "surface";
  type Pad = "default" | "tight" | "none";
  type Width = "default" | "narrow" | "wide" | "full";

  type Props = {
    tone?: Tone;
    pad?: Pad;
    width?: Width;
    rule?: boolean;
    contentClass?: string;
    children: Snippet;
  } & HTMLAttributes<HTMLElement>;

  let {
    tone = "page",
    pad = "default",
    width = "default",
    rule = false,
    class: className = "",
    contentClass = "",
    children,
    ...rest
  }: Props = $props();

  const TONE = {
    page: "",
    panel: "bg-background-subtle",
    accent: "bg-primary text-primary-foreground",
    surface: "bg-surface",
  } as const satisfies Record<Tone, string>;

  const PAD = {
    default: "py-12 md:py-16 lg:py-24",
    tight: "py-12 lg:py-16",
    none: "",
  } as const satisfies Record<Pad, string>;

  const CAP = {
    default: "max-w-[1200px]",
    narrow: "max-w-[880px]",
    wide: "max-w-[1440px]",
    full: "",
  } as const satisfies Record<Width, string>;

  const GUTTER = "px-6 md:px-8 lg:px-12 xl:px-24";

  let toneClass = $derived(TONE[tone]);
  let padClass = $derived(PAD[pad]);
  let capClass = $derived(CAP[width]);
</script>

<section class={cn(toneClass, padClass, rule && "border-t border-border", className)} {...rest}>
  <div class={cn("mx-auto w-full", GUTTER, capClass, contentClass)}>{@render children()}</div>
</section>
