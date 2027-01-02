import { cn } from "@/lib/utils";

/** Quiet text link for secondary actions, with a 44px tap area. */
export const textActionClass =
  "inline-flex min-h-11 items-center text-sm text-[var(--color-green)] underline-offset-2 hover:underline disabled:cursor-not-allowed disabled:opacity-60";

export function TextAction({
  destructive = false,
  className,
  ...props
}: React.ButtonHTMLAttributes<HTMLButtonElement> & { destructive?: boolean }) {
  return (
    <button
      type="button"
      className={cn(textActionClass, destructive && "text-[var(--color-error)]", className)}
      {...props}
    />
  );
}
