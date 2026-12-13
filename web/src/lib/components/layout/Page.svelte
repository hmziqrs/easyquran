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
    prose: "max-w-[46rem]",
    wide: "",
  } as const satisfies Record<Measure, string>;
</script>

<Container class={cn("pt-12 pb-16 md:pt-24", className)} {...rest}>
  <div class={cn("flex flex-col gap-12", MEASURE[measure])}>{@render children()}</div>
</Container>
