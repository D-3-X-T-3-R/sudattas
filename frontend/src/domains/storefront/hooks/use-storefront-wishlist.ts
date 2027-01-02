import { prefersReducedMotion } from "@/lib/reduced-motion";
import { useCallback, useEffect, useRef, useState } from "react";
import { fetchApiEnvelope } from "@/lib/api-envelope";
import type { Product } from "@/lib/schemas";

type ToastArgs = { group?: string; title: string; description: string; variant?: "default" | "success" | "error" };

type UseStorefrontWishlistProps = {
  status: "authenticated" | "loading" | "unauthenticated";
  accountKey?: string | null;
  showToast: (args: ToastArgs) => void;
  announce: (message: string, politeness?: "polite" | "assertive") => void;
};

export function useStorefrontWishlist({
  status,
  accountKey,
  showToast,
  announce,
}: UseStorefrontWishlistProps) {
  const [wishlist, setWishlist] = useState<Record<string, boolean>>({});
  const lastToastRef = useRef<{ key: string; at: number } | null>(null);
  const pending = useRef(new Map<string, Promise<void>>());
  const committed = useRef<Record<string, boolean>>({});
  const accountSignal = useRef<AbortSignal | null>(null);
  const touchedDuringLoad = useRef(new Set<string>());

  useEffect(() => {
    if (status !== "authenticated") return;
    const controller = new AbortController();
    const pendingWrites = pending.current;
    accountSignal.current = controller.signal;
    const touched = new Set<string>();
    touchedDuringLoad.current = touched;
    void (async () => {
      try {
        const productIds = await fetchApiEnvelope<string[]>("/api/account/wishlist", {
          cache: "no-store",
          signal: controller.signal,
        });
        if (controller.signal.aborted) return;
        const next: Record<string, boolean> = {};
        for (const id of productIds ?? []) next[id] = true;
        const authoritative = { ...next };
        for (const id of touched) {
          delete next[id];
          if (id in committed.current) authoritative[id] = committed.current[id];
        }
        committed.current = authoritative;
        setWishlist((previous) => {
          const merged = { ...next };
          for (const id of touched) if (id in previous) merged[id] = previous[id];
          return merged;
        });
      } catch {
        if (!controller.signal.aborted) {
          showToast({
            group: "wishlist",
            title: "Wishlist",
            variant: "error", description: "Could not sync wishlist right now.",
          });
        }
      }
    })();
    return () => {
      controller.abort();
      pendingWrites.clear();
      committed.current = {};
    };
  }, [status, accountKey, showToast]);

  /** The heart and the flying photo show the change, so a message appears only for reduced motion. */
  const confirmChange = useCallback((wished: boolean) => {
    const description = wished ? "Added to wishlist." : "Removed from wishlist.";
    if (prefersReducedMotion()) showToast({ group: "wishlist", title: "Wishlist", description });
    announce(description);
  }, [announce, showToast]);

  const toggleWish = useCallback(
    (product: Product) => {
      if (status === "authenticated") {
        const signal = accountSignal.current;
        if (!signal || signal.aborted) return;
        const currentlyWished = !!wishlist[product.id];
        const nextWished = !currentlyWished;
        setWishlist((prev) => ({ ...prev, [product.id]: nextWished }));
        const id = product.id;
        touchedDuringLoad.current.add(id);
        if (!(id in committed.current)) committed.current[id] = currentlyWished;
        const prior = pending.current.get(id) ?? Promise.resolve();
        const operation = prior.then(async () => {
          if (signal.aborted) return;
          try {
            await fetchApiEnvelope<boolean>("/api/account/wishlist", {
              method: nextWished ? "POST" : "DELETE",
              signal,
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({ productId: product.id }),
            });
            if (signal.aborted) return;
            committed.current[id] = nextWished;
            if (signal.aborted || pending.current.get(id) !== operation) return;
            confirmChange(nextWished);
          } catch {
            if (pending.current.get(id) !== operation) return;
            setWishlist((prev) => ({ ...prev, [id]: committed.current[id] }));
            showToast({
              group: "wishlist",
              title: "Wishlist",
              variant: "error", description: "Could not update wishlist. Please retry.",
            });
            announce("Could not update wishlist. Please retry.", "assertive");
          }
        }).finally(() => {
          if (pending.current.get(id) === operation) pending.current.delete(id);
        });
        pending.current.set(id, operation);
        return;
      }

      let nextWished = false;
      setWishlist((prev) => {
        nextWished = !prev[product.id];
        return { ...prev, [product.id]: nextWished };
      });

      queueMicrotask(() => {
        const now = Date.now();
        const toastKey = `wish-${product.id}-${nextWished ? "on" : "off"}`;
        const last = lastToastRef.current;
        if (!last || last.key !== toastKey || now - last.at > 200) {
          confirmChange(nextWished);
          lastToastRef.current = { key: toastKey, at: now };
        }
      });
    },
    [announce, confirmChange, showToast, status, wishlist]
  );

  return { wishlist, toggleWish };
}
