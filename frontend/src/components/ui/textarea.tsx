import * as React from "react";
import { cn } from "@/lib/utils";
import { fieldClassName } from "@/components/ui/field";

const Textarea = React.forwardRef<HTMLTextAreaElement, React.TextareaHTMLAttributes<HTMLTextAreaElement>>(
  ({ className, ...props }, ref) => (
    <textarea ref={ref} className={cn(fieldClassName, "py-2", className)} {...props} />
  )
);
Textarea.displayName = "Textarea";

export { Textarea };
