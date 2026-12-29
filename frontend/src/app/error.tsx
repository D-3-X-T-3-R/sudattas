"use client";

import Link from "next/link";
import { ErrorState, PageShell } from "@/components/ui/page-shell";
import { Button } from "@/components/ui/button";

export default function GlobalError({
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  return (
    <PageShell>
      <ErrorState
        title="We could not load this page"
        message="Please try again. If the issue continues, contact support and we will help you complete your order journey."
        action={
          <div className="flex flex-col gap-2 lg:flex-row">
            <Button
              type="button"
              onClick={() => reset()}
            >
              Try Again
            </Button>
            <Button asChild variant="outline">
              <Link
                href="/"
              >
                Continue Shopping
              </Link>
            </Button>
            <Button asChild variant="outline">
              <Link
                href="/contact"
              >
                Contact Support
              </Link>
            </Button>
          </div>
        }
      />
    </PageShell>
  );
}
