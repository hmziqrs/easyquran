<script lang="ts">
	import { Tabs as TabsPrimitive } from "bits-ui";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: TabsPrimitive.ListProps = $props();

	const listClass = "inline-flex h-9 items-center gap-1 rounded-control border border-border p-1";
</script>

<TabsPrimitive.List
	bind:ref
	data-slot="tabs-list"
	class={cn(listClass, className)}
	{...restProps}
/>
