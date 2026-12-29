import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-[var(--radius-control)] border py-[var(--control-pad-y)] font-semibold uppercase tracking-[var(--control-tracking)] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--color-focus)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--color-ivory)] disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default: "border-[var(--color-green)] bg-[var(--color-green)] text-white shadow-[0_1px_0_rgba(255,255,255,0.08)_inset] hover:bg-[var(--color-green-2)] hover:border-[var(--color-green-2)] hover:shadow-[var(--shadow-action)]",
        outline: "border-[var(--color-line-strong)] bg-[var(--color-surface)] text-[var(--color-ink)] hover:border-[var(--color-gold)] hover:text-[var(--color-green)]",
        gold: "border-[var(--color-gold)] bg-[var(--color-gold)] text-[var(--color-ink)] hover:border-[var(--color-gold-soft)] hover:bg-[var(--color-gold-soft)]",
        ghost: "border-transparent bg-transparent text-[var(--color-ink)] hover:bg-[var(--color-surface-soft)]",
      },
      size: {
        default: "min-h-[var(--control-height)] px-[var(--control-pad)] text-[length:var(--control-font)]",
        sm: "min-h-[var(--control-height)] px-[var(--control-pad-sm)] text-[length:var(--control-font-sm)]",
        lg: "min-h-[var(--control-height-lg)] px-[var(--control-pad-lg)] text-[length:var(--control-font)]",
        icon: "h-[var(--control-height)] w-[var(--control-height)] shrink-0 p-0",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  }
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, asChild = false, ...props }, ref) => {
    const Comp = asChild ? Slot : "button";
    return (
      <Comp
        data-button-press={asChild ? "" : undefined}
        className={cn(buttonVariants({ variant, size, className }))}
        ref={ref}
        {...props}
      />
    );
  }
);
Button.displayName = "Button";

export { Button, buttonVariants };
