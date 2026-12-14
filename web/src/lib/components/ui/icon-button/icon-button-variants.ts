import { tv, type VariantProps } from "tailwind-variants";

export const iconButtonVariants = tv(
  {
    base: "inline-flex shrink-0 cursor-pointer items-center justify-center border border-transparent bg-transparent font-sans transition-[background-color,border-color,color] duration-150 ease-out focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-50 [&_svg]:shrink-0",
    variants: {
      variant: {
        ghost: "text-foreground-secondary hover:bg-surface-hover hover:text-foreground",
        secondary:
          "bg-transparent text-foreground border-border hover:border-border-strong hover:bg-brand/5",
        primary: "bg-primary text-primary-foreground hover:bg-primary-hover",
      },
      size: {
        sm: "size-9 rounded-control [&_svg]:size-[18px] [&_svg]:stroke-[1.75]",
        md: "size-11 rounded-control [&_svg]:size-5 [&_svg]:stroke-[1.75]",
        lg: "size-12 rounded-control [&_svg]:size-6 [&_svg]:stroke-[1.75]",
      },
    },
    defaultVariants: { variant: "ghost", size: "md" },
  },
  { twMerge: true },
);

export type IconButtonVariant = VariantProps<typeof iconButtonVariants>["variant"];
export type IconButtonSize = VariantProps<typeof iconButtonVariants>["size"];
