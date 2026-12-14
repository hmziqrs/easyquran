import { tv, type VariantProps } from "tailwind-variants";

import { rampTwMergeConfig } from "#lib/utils.js";

export const buttonVariants = tv(
  {
    base: "group inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-control border border-transparent font-sans tracking-tight transition-[background-color,border-color,color,filter] duration-150 ease-out focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-50",
    variants: {
      variant: {
        primary: "bg-primary text-primary-foreground font-medium hover:bg-primary-hover",
        secondary:
          "bg-transparent text-foreground border-border hover:border-border-strong hover:bg-brand/5",
        ghost: "bg-transparent text-foreground hover:bg-surface-hover",
        accent: "bg-primary text-primary-foreground font-medium hover:bg-primary-hover",
        quiet:
          "bg-transparent text-foreground-secondary px-2 hover:text-foreground hover:bg-surface-hover",
        ink: "bg-primary-foreground text-primary hover:brightness-105",
        "outline-ink": "bg-transparent text-foreground border-border-strong hover:bg-surface-hover",
      },
      size: {
        sm: "h-9 px-4 text-caption",
        md: "min-h-11 px-6 text-body-s",
        lg: "min-h-12 px-7 text-body",
        icon: "size-11 p-0",
        "icon-sm": "size-9 p-0",
      },
    },
    defaultVariants: { variant: "primary", size: "md" },
  },
  { twMerge: true, twMergeConfig: rampTwMergeConfig },
);

export type ButtonVariant = VariantProps<typeof buttonVariants>["variant"];
export type ButtonSize = VariantProps<typeof buttonVariants>["size"];
