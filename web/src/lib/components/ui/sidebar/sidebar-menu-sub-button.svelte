<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { Snippet } from "svelte";
	import type { HTMLAnchorAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		children,
		child,
		class: className,
		size = "md",
		isActive = false,
		...restProps
	}: WithElementRef<HTMLAnchorAttributes> & {
		// eslint-disable-next-line anti-slop/no-unsafe-dictionary-type -- bits-ui child-snippet prop bag: mergeProps output carries arbitrary HTML/data attrs forwarded straight onto the element, so no fixed shape exists
		child?: Snippet<[{ props: Record<string, unknown> }]>;
		size?: "sm" | "md";
		isActive?: boolean;
	} = $props();

	const mergedProps = $derived({
		class: cn(
			"h-9 gap-2 rounded-control px-2 text-sidebar-foreground hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring active:bg-brand/10 active:text-foreground data-[size=md]:text-sm data-[size=sm]:text-xs data-active:bg-brand/10 data-active:text-brand-ink dark:data-active:bg-brand/20 [&>svg]:size-4 [&>svg]:text-sidebar-accent-foreground flex min-w-0 items-center overflow-hidden outline-hidden group-data-[collapsible=icon]:hidden disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50 [&>span:last-child]:truncate [&>svg]:shrink-0",
			className
		),
		"data-slot": "sidebar-menu-sub-button",
		"data-sidebar": "menu-sub-button",
		"data-size": size,
		// why: Tailwind data-active matches attribute presence, so "false" would style inactive rows.
		"data-active": isActive ? "true" : undefined,
		...restProps,
	});
</script>

{#if child}
	{@render child({ props: mergedProps })}
{:else}
	<a bind:this={ref} {...mergedProps}>
		{@render children?.()}
	</a>
{/if}
