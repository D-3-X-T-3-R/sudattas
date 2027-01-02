import { prefersReducedMotion } from "@/lib/reduced-motion";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Product } from "@/lib/schemas";
import { orderLimitProblem } from "@/lib/order-limit";
import { getGuestSessionId, ensureGuestSession } from "@/lib/session";
import {
  fetchCartLines,
  addCartItem,
  updateCartItem,
  deleteCartItem,
  type CartLineMapped,
} from "@/lib/cart-api";

type ToastArgs = { group?: string; title: string; description: string; variant?: "default" | "success" | "error" };

type CartState = Record<
  string,
  { id: string; product: Product; qty: number; sizeName?: string | null; unavailable?: boolean }
>;

function cartLinesToState(lines: CartLineMapped[]): CartState {
  const state: CartState = {};
  for (const line of lines) {
    state[line.id] = {
      id: line.id,
      product: line.product,
      qty: line.qty,
      sizeName: line.sizeName ?? null,
      unavailable: line.unavailable,
    };
  }
  return state;
}

function getVariantId(product: Product, sizeName?: string | null): string | null {
  const stock = product.variantStock ?? [];
  if (stock.length === 0) return null;
  if (sizeName && sizeName !== "Free Size") {
    const row = stock.find((variant) => variant.sizeName === sizeName);
    return row?.variantId ?? null;
  }
  return stock[0]?.variantId ?? null;
}

function isBackendCartId(id: string): boolean {
  return /^\d+$/.test(id);
}

type UseStorefrontCartProps = {
  showToast: (args: ToastArgs) => void;
  announce: (message: string, politeness?: "polite" | "assertive") => void;
};

export function useStorefrontCart({ showToast, announce }: UseStorefrontCartProps) {
  const [cart, setCart] = useState<CartState>({});
  const [cartLoading, setCartLoading] = useState(true);
  const lastToastRef = useRef<{ key: string; at: number } | null>(null);
  const inFlightRef = useRef<Set<string>>(new Set());
  const cartRef = useRef<CartState>({});
  const queueRef = useRef(Promise.resolve());
  const enqueue = useCallback(<T,>(operation: () => Promise<T>): Promise<T> => {
    const next = queueRef.current.then(operation);
    queueRef.current = next.then(() => undefined, () => undefined);
    return next;
  }, []);
  const applyCart = useCallback((next: CartState) => {
    cartRef.current = next;
    setCart(next);
  }, []);
  /** Add and update replies hold only the changed line, so merge them into the bag. Delete replies hold every remaining line. */
  const mergeCartLines = useCallback((lines: CartLineMapped[]) => {
    applyCart({ ...cartRef.current, ...cartLinesToState(lines) });
  }, [applyCart]);

  useEffect(() => {
    cartRef.current = cart;
  }, [cart]);

  const reloadCartFromBackend = useCallback(() => enqueue(async () => {
    setCartLoading(true);
    try {
      await ensureGuestSession();
      const lines = await fetchCartLines();
      applyCart(lines ? cartLinesToState(lines) : {});
    } finally {
      setCartLoading(false);
    }
  }), [applyCart, enqueue]);

  useEffect(() => {
    void reloadCartFromBackend();
  }, [reloadCartFromBackend]);

  /** Tells the customer and returns true when `extra` more would go over the shop's limit. */
  const refusedByLimit = useCallback((product: Product, extra: number): boolean => {
    const problem = orderLimitProblem(Object.values(cartRef.current), product, extra);
    if (!problem) return false;
    showToast({ group: "cart", title: "Bag", variant: "error", description: problem });
    announce(problem, "assertive");
    return true;
  }, [announce, showToast]);

  const addToCart = useCallback(
    async (product: Product, qty = 1, sizeName?: string | null): Promise<boolean> => {
      if (refusedByLimit(product, qty)) return false;
      const variantId = getVariantId(product, sizeName);
      const sessionId = (await ensureGuestSession()) ?? getGuestSessionId();

      if (variantId && sessionId) {
        const lines = await addCartItem(variantId, qty, sessionId);
        if (lines) {
          mergeCartLines(lines);
          const now = Date.now();
          const toastKey = `cart-add-${product.id}`;
          const last = lastToastRef.current;
          if (!last || last.key !== toastKey || now - last.at > 200) {
            // Otherwise the flying photo confirms it.
            if (prefersReducedMotion()) showToast({ group: "cart", title: "Bag", description: "Added to bag." });
            announce(`Added ${product.name} to bag.`);
            lastToastRef.current = { key: toastKey, at: now };
          }
          return true;
        }
      }

      showToast({
        group: "cart",
        title: "Bag",
        variant: "error", description: "Could not update bag right now. Please retry.",
      });
      announce("Could not update bag right now. Please retry.", "assertive");
      return false;
    },
    [announce, mergeCartLines, refusedByLimit, showToast]
  );

  const finalizeOp = (opKey: string) => {
    inFlightRef.current.delete(opKey);
  };

  const addToCartWrapped = useCallback(
    async (product: Product, qty = 1, sizeName?: string | null): Promise<boolean> => {
      const opKey = `add:${product.id}:${sizeName ?? "free"}`;
      if (inFlightRef.current.has(opKey)) return false;
      inFlightRef.current.add(opKey);
      try {
        return await enqueue(() => addToCart(product, qty, sizeName));
      } finally {
        finalizeOp(opKey);
      }
    },
    [addToCart, enqueue]
  );

  const decCart = useCallback(
    async (id: string) => {
      const opKey = `dec:${id}`;
      if (inFlightRef.current.has(opKey)) return;
      inFlightRef.current.add(opKey);
      try {
        await enqueue(async () => {
          const line = cartRef.current[id];
          if (!line) return;
          const sessionId = getGuestSessionId();

          if (isBackendCartId(id) && sessionId) {
            const newQty = line.qty - 1;
            if (newQty < 1) {
              const lines = await deleteCartItem(id, sessionId);
              if (lines) applyCart(cartLinesToState(lines));
              else showToast({ group: "cart", title: "Bag", variant: "error", description: "Could not update bag right now. Please retry." });
            } else {
              const variantId = getVariantId(line.product, line.sizeName);
              if (!variantId) {
                showToast({ group: "cart", title: "Bag", variant: "error", description: "Could not update bag right now. Please retry." });
                return;
              }
              const lines = await updateCartItem(id, variantId, newQty, sessionId);
              if (lines) mergeCartLines(lines);
              else showToast({ group: "cart", title: "Bag", variant: "error", description: "Could not update bag right now. Please retry." });
            }
            return;
          }

          setCart((prev) => {
            const current = prev[id];
            if (!current) return prev;
            if (current.qty <= 1) {
              const rest = { ...prev };
              delete rest[id];
              return rest;
            }
            return { ...prev, [id]: { ...current, qty: current.qty - 1 } };
          });
        });
      } finally {
        finalizeOp(opKey);
      }
    },
    [applyCart, enqueue, mergeCartLines, showToast]
  );

  const incCart = useCallback(
    async (id: string) => {
      const opKey = `inc:${id}`;
      if (inFlightRef.current.has(opKey)) return;
      inFlightRef.current.add(opKey);
      try {
        await enqueue(async () => {
          const line = cartRef.current[id];
          if (!line || refusedByLimit(line.product, 1)) return;
          const sessionId = getGuestSessionId();

          if (isBackendCartId(id) && sessionId) {
            const variantId = getVariantId(line.product, line.sizeName);
            if (!variantId) return;
            const lines = await updateCartItem(id, variantId, line.qty + 1, sessionId);
            if (lines) mergeCartLines(lines);
            else showToast({ group: "cart", title: "Bag", variant: "error", description: "Could not update bag right now. Please retry." });
            return;
          }

          setCart((prev) => {
            const current = prev[id];
            if (!current) return prev;
            return { ...prev, [id]: { ...current, qty: current.qty + 1 } };
          });
        });
      } finally {
        finalizeOp(opKey);
      }
    },
    [enqueue, mergeCartLines, refusedByLimit, showToast]
  );

  const removeCart = useCallback(
    async (id: string) => {
      const opKey = `rm:${id}`;
      if (inFlightRef.current.has(opKey)) return;
      inFlightRef.current.add(opKey);
      try {
        await enqueue(async () => {
          const sessionId = getGuestSessionId();
          if (isBackendCartId(id) && sessionId) {
            const lines = await deleteCartItem(id, sessionId);
            if (lines) applyCart(cartLinesToState(lines));
            else showToast({ group: "cart", title: "Bag", variant: "error", description: "Could not update bag right now. Please retry." });
            return;
          }

          setCart((prev) => {
            const rest = { ...prev };
            delete rest[id];
            return rest;
          });
        });
      } finally {
        finalizeOp(opKey);
      }
    },
    [applyCart, enqueue, showToast]
  );

  const cartLines = useMemo(() => Object.values(cart), [cart]);

  return {
    cart,
    cartLoading,
    cartLines,
    addToCart: addToCartWrapped,
    decCart,
    incCart,
    removeCart,
    reloadCartFromBackend,
  };
}
