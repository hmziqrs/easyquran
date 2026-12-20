<script lang="ts">
  import { ICONS, type IconDef, type IconName } from "./icons";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import { uiDirection, type UiLocale } from "#lib/i18n/locales.js";

  let {
    name,
    size = 16,
    class: className = "",
    title,
  }: { name: IconName; size?: number | string; class?: string; title?: string } = $props();

  const icon = $derived(ICONS[name]);
  const stroked = $derived("stroke" in icon && icon.stroke === true);
  const labelled = $derived(title !== undefined);

  const DIRECTIONAL: ReadonlySet<IconName> = new Set(["arrow-right"]);
  const rtl = uiDirection(getLocale() as UiLocale) === "rtl";

  function mirrorTransform(def: IconDef): string | undefined {
    if (!DIRECTIONAL.has(name) || !rtl) return undefined;
    const width = Number.parseFloat(def.viewBox.split(/\s+/)[2] ?? "0");
    if (!Number.isFinite(width) || width <= 0) return undefined;
    return `scale(-1 1) translate(${-width} 0)`;
  }
</script>

{#if icon}
  <svg
    class={className}
    width={size}
    height={size}
    viewBox={icon.viewBox}
    fill={stroked ? "none" : "currentColor"}
    stroke={stroked ? "currentColor" : undefined}
    stroke-width={stroked ? 2 : undefined}
    stroke-linecap={stroked ? "round" : undefined}
    stroke-linejoin={stroked ? "round" : undefined}
    role={labelled ? "img" : "presentation"}
    aria-hidden={labelled ? undefined : "true"}
    aria-label={title}
  >
    {#if labelled}<title>{title}</title>{/if}
    <path d={icon.d} transform={mirrorTransform(icon)} />
  </svg>
{/if}
