<script lang="ts">
	import { cn, type WithElementRef, type WithoutChildren } from "#lib/utils.js";
	import type { HTMLTextareaAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		value = $bindable(),
		class: className,
		"data-slot": dataSlot = "textarea",
		...restProps
	}: WithoutChildren<WithElementRef<HTMLTextareaAttributes>> = $props();

	const textareaClass =
		"border-border bg-background text-foreground placeholder:text-muted-foreground flex field-sizing-content min-h-16 w-full rounded-control border px-3 py-2 text-body-s transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring aria-invalid:border-danger disabled:cursor-not-allowed disabled:opacity-50";
</script>

<textarea
	bind:this={ref}
	data-slot={dataSlot}
	class={cn(textareaClass, className)}
	bind:value
	{...restProps}
></textarea>
