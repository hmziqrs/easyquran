<script lang="ts">
  import { cn } from "#lib/utils.js";
  import type { HTMLAttributes } from "svelte/elements";
  import type { Snippet } from "svelte";
  import Container from "./Container.svelte";

  type Measure = "prose" | "wide";

  let {
    measure = "prose",
    class: className = "",
    children,
    ...rest
  }: {
    measure?: Measure;
    class?: string;
    children: Snippet;
  } & HTMLAttributes<HTMLDivElement> = $props();

  const MEASURE = {
    prose: "max-w-[680px]",
    wide: "",
  } as const satisfies Record<Measure, string>;
</script>

<Container class={cn("py-12 md:py-16", className)} {...rest}>
  <div class={cn("flex flex-col gap-8", MEASURE[measure])}>{@render children()}</div>
</Container>
