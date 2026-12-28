"use client";

import * as React from "react";
import { cn } from "@/lib/utils";

export type InputProps = React.InputHTMLAttributes<HTMLInputElement>;

const Input = React.forwardRef<HTMLInputElement, InputProps>(
  ({ className, type, onBlur, onChange, onInvalid, maxLength, ...props }, ref) => {
    const [validationMessage, setValidationMessage] = React.useState("");
    const touched = React.useRef(false);
    const errorId = React.useId();
    function validate(input: HTMLInputElement) {
      input.setCustomValidity("");
      if (props.required && !input.value.trim()) input.setCustomValidity("This field is required.");
      else if (input.value && props.inputMode === "numeric" && !/^-?\d+$/.test(input.value)) input.setCustomValidity("Enter a whole number.");
      else if (input.value && props.inputMode === "decimal" && !/^\d+(\.\d{1,2})?$/.test(input.value)) input.setCustomValidity("Enter a positive amount with up to 2 decimal places.");
      setValidationMessage(input.validationMessage);
    }
    return (
      <>
      <input
        type={type}
        maxLength={maxLength ?? (type === "tel" ? 20 : type === "email" ? 254 : type === "search" ? 200 : 500)}
        className={cn(
          "flex h-11 w-full rounded-md border border-[var(--color-line)] bg-[var(--color-surface)] px-3 py-2 text-sm text-[var(--color-ink)] outline-none transition-colors placeholder:text-[var(--color-muted)] focus:border-[var(--color-green)] focus:bg-white focus:ring-2 focus:ring-[var(--color-focus)] disabled:cursor-not-allowed disabled:opacity-50",
          className
        )}
        ref={ref}
        {...props}
        aria-invalid={props["aria-invalid"] || Boolean(validationMessage)}
        aria-describedby={[props["aria-describedby"], validationMessage ? errorId : null].filter(Boolean).join(" ") || undefined}
        onBlur={event => { touched.current = true; validate(event.currentTarget); onBlur?.(event); }}
        onChange={event => { if (touched.current) validate(event.currentTarget); onChange?.(event); }}
        onInvalid={event => { touched.current = true; validate(event.currentTarget); onInvalid?.(event); }}
      />
      {validationMessage && <span id={errorId} role="alert" className="mt-1 block text-xs text-[var(--color-error)]">{validationMessage}</span>}
      </>
    );
  }
);
Input.displayName = "Input";

export { Input };
