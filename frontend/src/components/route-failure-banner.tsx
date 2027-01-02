"use client";

import type { RouteFailureUi } from "@/lib/route-state";
import { Button } from "@/components/ui/button";

type RouteFailureBannerProps = {
  failure: RouteFailureUi;
  onRetry?: () => void;
  onSignIn?: () => void;
  className?: string;
};

function variantClasses(kind: RouteFailureUi["kind"]): string {
  if (kind === "retryable") return "border-amber-200 bg-amber-50 text-amber-900";
  if (kind === "unauthorized" || kind === "stale") {
    return "border-[var(--color-error)] bg-[var(--color-error)]/10 text-[var(--color-error)]";
  }
  return "border-[var(--color-error)] bg-[var(--color-error)]/10 text-[var(--color-error)]";
}

export function RouteFailureBanner({
  failure,
  onRetry,
  onSignIn,
  className,
}: RouteFailureBannerProps) {
  const showRetry = failure.kind === "retryable" && Boolean(onRetry);
  const showSignIn =
    (failure.kind === "unauthorized" || failure.kind === "stale") &&
    Boolean(onSignIn);

  return (
    <div
      role="alert"
      className={`rounded-xl border px-4 py-3 text-sm ${variantClasses(failure.kind)} ${className ?? ""}`}
    >
      <p className="font-semibold">{failure.title}</p>
      <p className="mt-1">{failure.message}</p>
      {(showRetry || showSignIn) && (
        <div className="mt-3 flex flex-wrap gap-2">
          {showRetry && (
            <Button
              type="button"
              onClick={onRetry}
              variant="outline" size="sm" className="border-current bg-transparent text-current hover:text-current"
            >
              Retry
            </Button>
          )}
          {showSignIn && (
            <Button
              type="button"
              onClick={onSignIn}
              variant="outline" size="sm" className="border-current bg-transparent text-current hover:text-current"
            >
              Sign in again
            </Button>
          )}
        </div>
      )}
    </div>
  );
}
