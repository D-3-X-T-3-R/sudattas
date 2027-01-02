import { PageShell } from "@/components/ui/page-shell";
import { UnpaidOrderView } from "@/domains/checkout/components/unpaid-order-view";

export default async function CheckoutFailedPage({
  searchParams,
}: {
  searchParams: Promise<{ orderId?: string; reason?: string }>;
}) {
  const params = await searchParams;

  return (
    <PageShell>
      <UnpaidOrderView orderId={params.orderId?.trim() ?? ""} reason={params.reason?.trim()} />
    </PageShell>
  );
}
