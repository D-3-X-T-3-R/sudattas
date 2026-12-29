import { getStorefrontSettings } from "@/lib/storefront-settings-server";
import Link from "next/link";
import { Check, Clock3, ShieldAlert } from "lucide-react";
import type { TimelineStep } from "@/components/status-timeline";
import { RefreshBag } from "@/components/refresh-bag";
import { PageShell } from "@/components/ui/page-shell";
import { Button } from "@/components/ui/button";
import { textActionClass } from "@/components/ui/text-action";
import { PaymentResult } from "@/domains/checkout/components/payment-result";

type SuccessVariant = "paid" | "pending" | "needs_review" | "cod";

function resolveSuccessVariant(raw?: string): SuccessVariant {
  const value = (raw ?? "").trim().toLowerCase();
  if (value === "cod") return "cod";
  if (value === "needs_review") return "needs_review";
  if (value === "paid" || value === "captured" || value === "confirmed") return "paid";
  return "pending";
}

function timelineForVariant(variant: SuccessVariant): TimelineStep[] {
  if (variant === "paid" || variant === "cod") {
    return [
      { label: "Order confirmed", state: "done" },
      { label: "Processing", state: "current" },
      { label: "Shipped", state: "pending" },
      { label: "Out for delivery", state: "pending" },
    ];
  }
  if (variant === "needs_review") {
    return [
      { label: "Order created", state: "done" },
      { label: "Payment review", detail: "Manual verification in progress", state: "current" },
      { label: "Order confirmation", state: "pending" },
      { label: "Shipment processing", state: "pending" },
    ];
  }
  return [
    { label: "Order created", state: "done" },
    { label: "Payment pending", detail: "Awaiting gateway confirmation", state: "current" },
    { label: "Order confirmation", state: "pending" },
    { label: "Shipment processing", state: "pending" },
  ];
}

export default async function CheckoutSuccessPage({
  searchParams,
}: {
  searchParams: Promise<{ orderId?: string; payment?: string; invoice?: string }>;
}) {
  const { cancelWindowHours } = await getStorefrontSettings();

  const params = await searchParams;
  const orderId = params.orderId?.trim() ?? "";
  const variant = resolveSuccessVariant(params.payment);
  const invoiceAvailable = (params.invoice ?? "").trim().toLowerCase() === "available";

  const headingByVariant: Record<SuccessVariant, string> = {
    paid: "Thank you. Your order has been placed.",
    pending: "We're confirming your payment",
    needs_review: "Your payment is under manual review",
    cod: "Your Cash on Delivery order is confirmed.",
  };

  const summaryByVariant: Record<SuccessVariant, string> = {
    paid: "Your payment is verified and your order is now in processing.",
    pending: "Please don't place another order yet. We'll update this order as soon as your payment is confirmed.",
    needs_review:
      "We received your payment update, but it needs manual verification. We'll contact you if action is needed.",
    cod: "We'll now prepare it for delivery.",
  };

  const iconByVariant = {
    paid: Check,
    cod: Check,
    pending: Clock3,
    needs_review: ShieldAlert,
  } as const;

  const confirmed = variant === "paid" || variant === "cod";

  return (
    <PageShell>
      <RefreshBag />
      <PaymentResult
        icon={iconByVariant[variant]}
        heading={headingByVariant[variant]}
        body={summaryByVariant[variant]}
        orderLabel={orderId ? `Order ${orderId}` : undefined}
        actions={
          <>
            <Button asChild size="lg"><Link href="/profile" data-button-press>View orders</Link></Button>
            <Button asChild size="lg" variant="outline"><Link href="/" data-button-press>Continue shopping</Link></Button>
          </>
        }
        links={
          <>
            {orderId && invoiceAvailable ? (
              <Link href={`/api/account/orders/${encodeURIComponent(orderId)}/invoice`} className={textActionClass}>Download invoice</Link>
            ) : null}
            <Link href="/contact" className={textActionClass}>Contact support</Link>
          </>
        }
        steps={timelineForVariant(variant)}
        note={confirmed ? `You can cancel from your orders for ${cancelWindowHours} hours after ordering. After that, you can refuse the parcel at delivery.` : undefined}
      />
    </PageShell>
  );
}
