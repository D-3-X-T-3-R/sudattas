import Link from "next/link";
import { PageShell, EmptyState } from "@/components/ui/page-shell";
import { Button } from "@/components/ui/button";

export default function NotFound() {
  return (
    <PageShell>
      <EmptyState
        title="Page not found"
        description="The link may be outdated or the page may have moved. Continue browsing collections or contact support for help."
        action={
          <div className="flex flex-col gap-2 lg:flex-row lg:justify-center">
            <Button asChild>
              <Link
                href="/"
                data-button-press
              >
                Continue Shopping
              </Link>
            </Button>
            <Button asChild variant="outline">
              <Link
                href="/contact"
                data-button-press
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
