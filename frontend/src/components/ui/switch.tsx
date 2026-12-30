import type { ComponentProps, ReactNode } from "react";
import { cn } from "@/lib/utils";

type SwitchProps = Omit<ComponentProps<"input">, "type" | "role" | "size">;

/** For a single yes/no. To pick several options from a list use `Checkbox`. */
export function Switch({ className, ...props }: SwitchProps) {
  return (
    <span className={cn("group/switch relative inline-flex h-6 w-11 shrink-0 has-disabled:opacity-50", className)}>
      <input
        type="checkbox"
        role="switch"
        className="peer h-6 w-11 cursor-pointer appearance-none rounded-full bg-[var(--admin-field-border)] outline-none checked:bg-[var(--color-green)] focus-visible:ring-2 focus-visible:ring-[var(--color-green)] focus-visible:ring-offset-2 disabled:cursor-not-allowed forced-colors:appearance-auto"
        {...props}
      />
      <span
        aria-hidden="true"
        className="pointer-events-none absolute left-0.5 top-0.5 grid size-5 place-items-center rounded-full bg-white text-[var(--color-green)] shadow-[var(--shadow-subtle)] transition-[translate,scale] duration-[220ms] ease-[cubic-bezier(0.34,1.4,0.64,1)] peer-checked:translate-x-5 peer-active:scale-90 motion-reduce:transition-none forced-colors:hidden"
      >
        <svg
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          strokeLinecap="round"
          strokeLinejoin="round"
          className="size-4 opacity-0 transition-[stroke-dashoffset,opacity] duration-100 [stroke-dasharray:1] [stroke-dashoffset:1] group-has-checked/switch:opacity-100 group-has-checked/switch:delay-100 group-has-checked/switch:duration-200 group-has-checked/switch:ease-out group-has-checked/switch:[stroke-dashoffset:0] motion-reduce:transition-none"
        >
          <path d="M5.25 10.5 8.5 13.75 14.75 6.75" pathLength={1} />
        </svg>
      </span>
    </span>
  );
}

/** A setting on its own row: label on the left, switch on the right. The whole row can be tapped. */
export function SwitchRow({ label, className, ...props }: SwitchProps & { label: ReactNode }) {
  return (
    <label
      className={cn(
        "flex min-h-[var(--control-height)] max-w-lg cursor-pointer items-center justify-between gap-4 rounded-[var(--radius-control)] border border-[var(--color-line)] bg-white px-4 py-2 text-sm font-medium text-[var(--color-ink)] transition-colors hover:border-[var(--color-line-strong)] has-disabled:cursor-not-allowed",
        className,
      )}
    >
      {label}
      <Switch {...props} />
    </label>
  );
}
