import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

type ToggleInputProps = Omit<ComponentProps<"input">, "type" | "role" | "size">;

/**
 * For picking any number of options from a list. For a single yes/no use `Switch`.
 * `className` styles the wrapper. Put it inside a `<label>` that is at least 44px high.
 */
export function Checkbox({ className, ...props }: ToggleInputProps) {
  return (
    <span className={cn("relative inline-grid size-5 shrink-0 place-items-center has-disabled:opacity-50", className)}>
      <input
        type="checkbox"
        className="peer size-5 cursor-pointer appearance-none rounded-[var(--radius-sm)] border-[1.5px] border-[var(--admin-field-border)] bg-white outline-none checked:border-[var(--color-green)] hover:border-[var(--color-green)] focus-visible:ring-2 focus-visible:ring-[var(--color-green)] focus-visible:ring-offset-2 active:scale-90 disabled:cursor-not-allowed forced-colors:appearance-auto"
        {...props}
      />
      <span
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 scale-50 rounded-[var(--radius-sm)] bg-[var(--color-green)] opacity-0 transition-[scale,opacity] duration-150 ease-in peer-checked:scale-100 peer-checked:opacity-100 peer-checked:duration-200 peer-checked:ease-[cubic-bezier(0.34,1.56,0.64,1)] peer-active:scale-90 motion-reduce:transition-none forced-colors:hidden"
      />
      <svg
        aria-hidden="true"
        viewBox="0 0 20 20"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.25"
        strokeLinecap="round"
        strokeLinejoin="round"
        className="pointer-events-none absolute inset-0 size-5 text-white opacity-0 transition-[stroke-dashoffset,opacity] duration-100 [stroke-dasharray:1] [stroke-dashoffset:1] peer-checked:opacity-100 peer-checked:delay-75 peer-checked:duration-200 peer-checked:ease-out peer-checked:[stroke-dashoffset:0] motion-reduce:transition-none forced-colors:hidden"
      >
        <path d="M5.25 10.5 8.5 13.75 14.75 6.75" pathLength={1} />
      </svg>
    </span>
  );
}
