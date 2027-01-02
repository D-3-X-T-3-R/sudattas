"use client";

import * as React from "react";
import * as DialogPrimitive from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";

const Dialog = DialogPrimitive.Root;
const DialogTrigger = DialogPrimitive.Trigger;
const DialogClose = DialogPrimitive.Close;
const DialogPortal = DialogPrimitive.Portal;
const DialogDescription = DialogPrimitive.Description;

const DialogOverlay = React.forwardRef<
  React.ElementRef<typeof DialogPrimitive.Overlay>,
  React.ComponentPropsWithoutRef<typeof DialogPrimitive.Overlay>
>(({ className, ...props }, ref) => (
  <DialogPrimitive.Overlay
    ref={ref}
    className={cn(
      "fixed inset-0 z-40 bg-black/30 backdrop-blur-[1px]",
      className
    )}
    {...props}
  />
));
DialogOverlay.displayName = DialogPrimitive.Overlay.displayName;

const DialogContent = React.forwardRef<
  React.ElementRef<typeof DialogPrimitive.Content>,
  React.ComponentPropsWithoutRef<typeof DialogPrimitive.Content> & {
    title?: string;
    /** Merged with default title styles when `title` is set. */
    titleClassName?: string;
    /** Set when children include a DialogDescription. */
    hasDescription?: boolean;
    showClose?: boolean;
    contentClassName?: string;
    headerClassName?: string;
    closeButtonClassName?: string;
    overlayClassName?: string;
    closeIcon?: React.ReactNode;
    footer?: React.ReactNode;
  }
>(({ className, children, title, titleClassName, hasDescription = false, showClose = true, contentClassName, headerClassName, closeButtonClassName, overlayClassName, closeIcon, footer, ...props }, ref) => (
  <DialogPortal>
    <DialogOverlay className={overlayClassName} />
    <DialogPrimitive.Content
      ref={ref}
      {...(!hasDescription ? { "aria-describedby": undefined } : {})}
      className={cn(
        "fixed left-1/2 top-1/2 z-50 flex max-h-[calc(100dvh-2rem)] w-[92vw] max-w-4xl -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-[var(--color-surface)] shadow-[var(--shadow-soft)] focus:outline-none",
        className
      )}
      {...props}
    >
      {(title || showClose) ? (
        <div className={cn("flex shrink-0 items-center justify-between border-b border-[var(--color-line)] px-4 py-3", headerClassName)}>
          {title ? (
            <DialogPrimitive.Title
              className={cn(
                "text-xs font-semibold uppercase tracking-[0.2em] text-[var(--color-muted)]",
                titleClassName
              )}
            >
              {title}
            </DialogPrimitive.Title>
          ) : (
            <DialogPrimitive.Title className="sr-only">Dialog</DialogPrimitive.Title>
          )}
          {showClose && (
            <DialogPrimitive.Close asChild>
              <Button variant="outline" size="icon" aria-label="Close" className={closeButtonClassName}>
                {closeIcon ?? <X className="h-5 w-5" />}
              </Button>
            </DialogPrimitive.Close>
          )}
        </div>
      ) : (
        <DialogPrimitive.Title className="sr-only">Dialog</DialogPrimitive.Title>
      )}
      <div className={cn("min-h-0 overflow-y-auto overscroll-contain p-[clamp(1rem,2vw,1.25rem)]", contentClassName)}>{children}</div>
      {footer && <div className="shrink-0 border-t border-[var(--color-line)] bg-[var(--color-surface)] p-4 pb-[max(1rem,env(safe-area-inset-bottom))]">{footer}</div>}
    </DialogPrimitive.Content>
  </DialogPortal>
));
DialogContent.displayName = DialogPrimitive.Content.displayName;

export {
  Dialog,
  DialogPortal,
  DialogOverlay,
  DialogTrigger,
  DialogClose,
  DialogContent,
  DialogDescription,
};
