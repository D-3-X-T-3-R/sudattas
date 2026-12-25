import { useEffect, useRef } from "react";
import { INR } from "@/lib/constants";

type BagMobileCheckoutBarProps = {
  selectedSubtotal: number;
  shippingAmount: number;
  discountAmount?: number;
  selectedCount: number;
  checkoutLoading?: boolean;
  visible?: boolean;
  onCheckout: () => void;
};

export function BagMobileCheckoutBar({
  selectedSubtotal,
  shippingAmount,
  discountAmount = 0,
  selectedCount,
  checkoutLoading = false,
  visible = true,
  onCheckout,
}: BagMobileCheckoutBarProps) {
  const total = Math.max(0, selectedSubtotal - discountAmount + shippingAmount);
  const bar = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const node = bar.current;
    if (!node || !visible) return;
    const root = document.documentElement;
    const update = () => root.style.setProperty("--checkout-bar-height", `${node.offsetHeight}px`);
    const observer = new ResizeObserver(update);
    observer.observe(node);
    update();
    return () => {
      observer.disconnect();
      root.style.removeProperty("--checkout-bar-height");
    };
  }, [visible]);
  return (
    <div
      ref={bar}
      aria-hidden={!visible}
      className={`fixed bottom-[var(--mobile-dock-offset)] left-0 right-0 z-30 border-t border-[var(--color-line)] bg-[var(--color-surface)]/98 px-4 py-3 shadow-[0_-8px_22px_rgba(45,42,38,0.07)] backdrop-blur-sm transition duration-200 ease-out lg:hidden ${
        visible ? "translate-y-0 opacity-100" : "pointer-events-none translate-y-3 opacity-0"
      }`}
    >
      <div className="flex items-center justify-between gap-4">
        <div>
          <p className="text-[10px] uppercase tracking-[0.18em] text-[var(--color-muted)]">Total</p>
          <p className="font-sans text-base font-bold text-[var(--color-green)]">{INR.format(total)}</p>
        </div>
        <button
          type="button"
          onClick={onCheckout}
          disabled={selectedCount === 0 || checkoutLoading || !visible}
          aria-busy={checkoutLoading}
          tabIndex={visible ? 0 : -1}
          className="flex-1 rounded-md border border-[var(--color-green)] bg-[var(--color-green)] py-3 text-xs font-semibold uppercase tracking-[0.16em] text-white transition-opacity hover:bg-[var(--color-green-2)] disabled:opacity-40"
        >
          {checkoutLoading ? "Processing..." : `Checkout (${selectedCount})`}
        </button>
      </div>
    </div>
  );
}
