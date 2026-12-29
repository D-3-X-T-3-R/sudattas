type Outcome = { orderId: string };

/** Where each payment result takes the customer. */
export function checkoutResultHandlers(navigate: (url: string) => void) {
  const go = (path: string, values: Record<string, string | undefined>) => {
    const params = new URLSearchParams();
    for (const [key, value] of Object.entries(values)) if (value) params.set(key, value);
    navigate(`${path}?${params.toString()}`);
  };
  return {
    onSuccess: ({ orderId, checkoutState }: Outcome & { checkoutState: string }) =>
      go("/checkout/success", { orderId, payment: checkoutState === "cod" ? "cod" : "paid" }),
    onPending: ({ orderId }: Outcome) => go("/checkout/success", { orderId, payment: "pending" }),
    onNeedsReview: ({ orderId }: Outcome) => go("/checkout/success", { orderId, payment: "needs_review" }),
    onFailure: ({ orderId, reason }: Outcome & { reason?: string }) => go("/checkout/failed", { orderId, reason }),
  };
}
