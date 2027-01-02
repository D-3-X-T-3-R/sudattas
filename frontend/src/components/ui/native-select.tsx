import * as React from "react";
import { cn } from "@/lib/utils";
import { fieldClassName, fieldHeightClassName } from "@/components/ui/field";

/** Browser-native select. Use `Select` when a custom-styled menu is needed. */
const NativeSelect = React.forwardRef<HTMLSelectElement, React.SelectHTMLAttributes<HTMLSelectElement>>(
  ({ className, ...props }, ref) => (
    <select ref={ref} className={cn(fieldClassName, fieldHeightClassName, className)} {...props} />
  )
);
NativeSelect.displayName = "NativeSelect";

export { NativeSelect };
