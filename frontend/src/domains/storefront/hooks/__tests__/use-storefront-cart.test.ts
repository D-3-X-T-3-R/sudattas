import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  ensureGuestSession: vi.fn(async () => "guest-1"),
  getGuestSessionId: vi.fn(() => "guest-1"),
  fetchCartLines: vi.fn(async () => []),
  addCartItem: vi.fn(),
  updateCartItem: vi.fn(),
  deleteCartItem: vi.fn(),
}));

vi.mock("@/lib/session", () => ({
  ensureGuestSession: mocks.ensureGuestSession,
  getGuestSessionId: mocks.getGuestSessionId,
}));

vi.mock("@/lib/cart-api", () => ({
  fetchCartLines: mocks.fetchCartLines,
  addCartItem: mocks.addCartItem,
  updateCartItem: mocks.updateCartItem,
  deleteCartItem: mocks.deleteCartItem,
}));

import { useStorefrontCart } from "@/domains/storefront/hooks/use-storefront-cart";

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

describe("useStorefrontCart in-flight dedupe", () => {
  beforeEach(() => {
    mocks.ensureGuestSession.mockClear();
    mocks.getGuestSessionId.mockClear();
    mocks.fetchCartLines.mockClear();
    mocks.addCartItem.mockClear();
    mocks.updateCartItem.mockClear();
    mocks.deleteCartItem.mockClear();
    mocks.fetchCartLines.mockResolvedValue([]);
  });

  it("keeps the mark on items that can no longer be ordered", async () => {
    const product = { id: "p1", name: "Saree" };
    mocks.fetchCartLines.mockResolvedValue([{ id: "1", product, qty: 1, sizeName: null, unavailable: true }] as never);
    const { result } = renderHook(() => useStorefrontCart({ showToast: vi.fn(), announce: vi.fn() }));
    await act(async () => {});
    expect(result.current.cartLines).toMatchObject([{ id: "1", unavailable: true }]);
  });

  it("updates cart state when addToCart succeeds", async () => {
    const showToast = vi.fn();
    const announce = vi.fn();

    const product = {
      id: "p1",
      name: "Saree",
      price: 100,
      pricePaise: 10000,
      rating: 4,
      reviews: 1,
      fabric: "Cotton",
      occasion: "Festive",
      description: "d",
      image: "x",
      imageAlt: "x",
      collection: "C",
      variantStock: [{ variantId: "v1", sizeId: "s", sizeName: "S", quantity: 2 }],
    };

    mocks.addCartItem.mockResolvedValueOnce([
      {
        id: "1",
        product,
        qty: 1,
        sizeName: "S",
      },
    ]);

    const { result } = renderHook(() => useStorefrontCart({ showToast, announce }));

    await act(async () => {
      expect(await result.current.addToCart(product as never, 1, "S")).toBe(true);
    });

    expect(result.current.cartLines).toHaveLength(1);
    expect(result.current.cartLines[0]?.id).toBe("1");
    // The flying photo confirms it on screen; screen readers still hear it.
    expect(showToast).not.toHaveBeenCalled();
    expect(announce).toHaveBeenCalledWith("Added Saree to bag.");

    // Without the animation, the message takes its place.
    vi.stubGlobal("matchMedia", () => ({ matches: true }));
    mocks.addCartItem.mockResolvedValueOnce([{ id: "1", product, qty: 2, sizeName: "S" }]);
    await act(async () => { await result.current.addToCart({ ...product, id: "p2" } as never, 1, "S"); });
    vi.unstubAllGlobals();
    expect(showToast).toHaveBeenCalledWith(expect.objectContaining({ description: "Added to bag." }));
  });

  it("prevents duplicate addToCart calls on rapid double click", async () => {
    const showToast = vi.fn();
    const announce = vi.fn();
    const addDef = deferred<never[] | null>();
    mocks.addCartItem.mockReturnValue(addDef.promise);

    const { result } = renderHook(() => useStorefrontCart({ showToast, announce }));

    const product = {
      id: "p1",
      name: "Saree",
      price: 100,
      pricePaise: 10000,
      rating: 4,
      reviews: 1,
      fabric: "Cotton",
      occasion: "Festive",
      description: "d",
      image: "x",
      imageAlt: "x",
      collection: "C",
      variantStock: [{ variantId: "v1", sizeId: "s", sizeName: "S", quantity: 2 }],
    };

    await act(async () => {
      void result.current.addToCart(product as never, 1, "S");
      void result.current.addToCart(product as never, 1, "S");
    });

    expect(mocks.addCartItem).toHaveBeenCalledTimes(1);

    await act(async () => {
      addDef.resolve([]);
      await Promise.resolve();
    });
  });

  describe("with other items already in the bag", () => {
    const line = (id: string, qty: number) => ({
      id,
      product: { id: `p${id}`, name: `Saree ${id}`, variantStock: [{ variantId: `v${id}`, sizeId: "s", sizeName: "S", quantity: 9 }] },
      qty,
      sizeName: "S",
    });
    const setup = async (...lines: ReturnType<typeof line>[]) => {
      mocks.fetchCartLines.mockResolvedValue(lines as never);
      const { result } = renderHook(() => useStorefrontCart({ showToast: vi.fn(), announce: vi.fn() }));
      await act(async () => {});
      const quantities = () => result.current.cartLines.map(({ id, qty }) => [id, qty]);
      expect(quantities()).toEqual(lines.map(({ id, qty }) => [id, qty]));
      return { result, quantities };
    };

    // The backend answers add and update with the changed line only.
    it("keeps them when a new item is added", async () => {
      const { result, quantities } = await setup(line("1", 1));
      mocks.addCartItem.mockResolvedValueOnce([line("2", 1)]);
      await act(async () => { await result.current.addToCart(line("2", 1).product as never, 1, "S"); });
      expect(quantities()).toEqual([["1", 1], ["2", 1]]);
    });

    it("raises the quantity when the same item is added again", async () => {
      const { result, quantities } = await setup(line("1", 1), line("2", 1));
      mocks.addCartItem.mockResolvedValueOnce([line("1", 2)]);
      await act(async () => { await result.current.addToCart(line("1", 1).product as never, 1, "S"); });
      expect(quantities()).toEqual([["1", 2], ["2", 1]]);
    });

    it("keeps them when a quantity goes up or down", async () => {
      const { result, quantities } = await setup(line("1", 1), line("2", 1));
      mocks.updateCartItem.mockResolvedValueOnce([line("1", 2)]);
      await act(async () => { await result.current.incCart("1"); });
      expect(quantities()).toEqual([["1", 2], ["2", 1]]);

      mocks.updateCartItem.mockResolvedValueOnce([line("1", 1)]);
      await act(async () => { await result.current.decCart("1"); });
      expect(quantities()).toEqual([["1", 1], ["2", 1]]);
      expect(mocks.updateCartItem).toHaveBeenLastCalledWith("1", "v1", 1, "guest-1");
    });

    // Delete answers with every remaining line, so the removed one must go.
    it("drops only the removed item", async () => {
      const { result, quantities } = await setup(line("1", 1), line("2", 1));
      mocks.deleteCartItem.mockResolvedValueOnce([line("2", 1)]);
      await act(async () => { await result.current.removeCart("1"); });
      expect(quantities()).toEqual([["2", 1]]);
    });

    describe("when the shop limits how many one order may hold", () => {
      const limited = (id: string, qty: number, sizeName: string) => {
        const base = line(id, qty);
        const product = { ...base.product, id: "p1", name: "Ivory Saree", maxPerOrder: 2,
          variantStock: [{ variantId: `v${id}`, sizeId: sizeName, sizeName, quantity: 9 }] };
        return { ...base, sizeName, product };
      };
      const open = async (...lines: ReturnType<typeof limited>[]) => {
        mocks.fetchCartLines.mockResolvedValue(lines as never);
        const showToast = vi.fn();
        const { result } = renderHook(() => useStorefrontCart({ showToast, announce: vi.fn() }));
        await act(async () => {});
        return { result, showToast };
      };

      it("counts every size and says why no more can be added", async () => {
        const { result, showToast } = await open(limited("1", 1, "S"), limited("2", 1, "M"));
        // The wishlist page doesn't know the limit, but the bag does.
        const product = { ...limited("1", 1, "S").product, maxPerOrder: undefined };
        await act(async () => { expect(await result.current.addToCart(product as never, 1, "S")).toBe(false); });
        expect(mocks.addCartItem).not.toHaveBeenCalled();
        expect(showToast).toHaveBeenCalledWith(expect.objectContaining({
          variant: "error", description: "Ivory Saree is limited to 2 per order. You already have 2 in your bag.",
        }));
      });

      it("doesn't raise a quantity above the limit, but lowers it", async () => {
        const { result, showToast } = await open(limited("1", 3, "S"));
        await act(async () => { await result.current.incCart("1"); });
        expect(mocks.updateCartItem).not.toHaveBeenCalled();
        expect(showToast).toHaveBeenCalledWith(expect.objectContaining({ description: expect.stringContaining("limited to 2 per order") }));
        mocks.updateCartItem.mockResolvedValueOnce([limited("1", 2, "S")]);
        await act(async () => { await result.current.decCart("1"); });
        expect(result.current.cartLines[0]?.qty).toBe(2);
      });

      it("adds up to the limit", async () => {
        const { result } = await open(limited("1", 1, "S"));
        mocks.addCartItem.mockResolvedValueOnce([limited("2", 1, "M")]);
        await act(async () => { expect(await result.current.addToCart(limited("2", 1, "M").product as never, 1, "M")).toBe(true); });
      });
    });

    it("drops an item lowered from one to zero", async () => {
      const { result, quantities } = await setup(line("1", 1), line("2", 1));
      mocks.deleteCartItem.mockResolvedValueOnce([line("2", 1)]);
      await act(async () => { await result.current.decCart("1"); });
      expect(quantities()).toEqual([["2", 1]]);
    });
  });
});
