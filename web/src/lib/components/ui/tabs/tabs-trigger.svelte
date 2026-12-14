<script lang="ts">
	import { Tabs as TabsPrimitive } from "bits-ui";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: TabsPrimitive.TriggerProps = $props();

	const triggerClass =
		"inline-flex h-full items-center justify-center rounded-control-inner px-3 text-sm font-medium text-foreground-secondary transition-colors hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring data-[state=active]:bg-brand/10 data-[state=active]:text-brand-ink dark:data-[state=active]:bg-brand/20 disabled:pointer-events-none disabled:opacity-50";
</script>

<TabsPrimitive.Trigger
	bind:ref
	data-slot="tabs-trigger"
	class={cn(triggerClass, className)}
	{...restProps}
/>
