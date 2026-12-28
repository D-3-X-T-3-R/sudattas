import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

export const alluraHeadingClass = "font-allura font-normal [-webkit-text-stroke:0.3px_currentColor]";

const heroHeadingVariants = cva(
  "tracking-[-0.02em]",
  {
    variants: {
      typeface: {
        allura: alluraHeadingClass,
        playfair: "font-display font-semibold",
      },
      size: {
        default: "text-[length:var(--fluid-hero,2.5rem)] lg:text-[length:var(--fluid-hero,5.25rem)]",
        sm: "text-[length:var(--fluid-hero-sm,2rem)] lg:text-[length:var(--fluid-hero-sm,3.9rem)]",
      },
      inverse: {
        true: "text-[var(--color-on-deep)]",
        false: "text-[var(--color-ink)]",
      },
    },
    defaultVariants: {
      typeface: "allura",
      size: "default",
      inverse: false,
    },
  }
);

export interface HeroHeadingProps
  extends React.HTMLAttributes<HTMLHeadingElement>,
    VariantProps<typeof heroHeadingVariants> {
  as?: "h1" | "h2";
}

export function HeroHeading({
  as: Tag = "h1",
  className,
  size,
  inverse,
  typeface,
  ...props
}: HeroHeadingProps) {
  return (
    <Tag
      className={cn(heroHeadingVariants({ size, inverse, typeface }), "leading-[1.08]", className)}
      {...props}
    />
  );
}

const sectionHeadingVariants = cva(
  `${alluraHeadingClass} tracking-[-0.01em] text-[var(--color-green)]`,
  {
    variants: {
      size: {
        default: "text-[length:var(--fluid-section,1.9rem)] lg:text-[length:var(--fluid-section,2.65rem)]",
        lg: "text-[length:var(--fluid-section-lg,2.2rem)] lg:text-[length:var(--fluid-section-lg,3.25rem)]",
      },
      inverse: {
        true: "text-[var(--color-on-deep)]",
        false: "",
      },
    },
    defaultVariants: {
      size: "default",
      inverse: false,
    },
  }
);

export interface SectionHeadingProps
  extends React.HTMLAttributes<HTMLHeadingElement>,
    VariantProps<typeof sectionHeadingVariants> {
  as?: "h1" | "h2";
}

export function SectionHeading({
  as: Tag = "h2",
  className,
  size,
  inverse,
  ...props
}: SectionHeadingProps) {
  return (
    <Tag
      className={cn(sectionHeadingVariants({ size, inverse }), "leading-[1.12]", className)}
      {...props}
    />
  );
}

const kickerVariants = cva("inline-flex items-center gap-2 text-[11px] uppercase tracking-[0.24em] font-semibold", {
  variants: {
    tone: {
      default: "text-[var(--color-muted)]",
      accent: "text-[var(--color-accent-gold)]",
      "accent-inverse": "text-[var(--color-gold-on-green)]",
      inverse: "text-[var(--color-on-deep-muted)]",
    },
  },
  defaultVariants: {
    tone: "default",
  },
});

export interface KickerProps
  extends React.HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof kickerVariants> {}

export function Kicker({ className, tone, ...props }: KickerProps) {
  return (
    <span
      className={cn(kickerVariants({ tone }), className)}
      {...props}
    />
  );
}
