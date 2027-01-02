import { beforeEach, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ gql: vi.fn(), customerId: vi.fn<() => string | null>() }));

vi.mock("@/lib/graphqlClient", () => ({ gql: mocks.gql }));
vi.mock("@/lib/authStore", () => ({ getAccessToken: () => null, getCustomerUserId: mocks.customerId }));
vi.mock("@/lib/session", () => ({
  ensureGuestSession: async () => "guest-1",
  getGuestSessionId: () => "guest-1",
}));

import { addCartItem, deleteCartItem, fetchCartLines, updateCartItem } from "@/lib/cart-api";

const productDetails = [{ productId: "9", name: "Ivory Kurti", amountPaise: "10000", formatted: "100.00", maxPerOrder: 2 }];
const items = [
  { cartId: "1", userId: "7", variantId: "3", quantity: "1", unavailable: true, productDetails },
  { cartId: "2", userId: "7", variantId: "4", quantity: "1", unavailable: false, productDetails },
];

beforeEach(() => {
  vi.unstubAllGlobals();
  mocks.gql.mockReset();
});

it("tells a guest's bag which items can no longer be ordered", async () => {
  mocks.customerId.mockReturnValue(null);
  mocks.gql.mockResolvedValue({ getCartItems: items });
  const lines = await fetchCartLines();
  expect(mocks.gql.mock.calls[0][0]).toMatch(/\bunavailable\b/);
  expect(lines?.map((line) => line.unavailable)).toEqual([true, false]);
});

it("tells a customer's bag which items can no longer be ordered", async () => {
  mocks.customerId.mockReturnValue("7");
  vi.stubGlobal("fetch", vi.fn(async () => Response.json({ ok: true, data: items })));
  const lines = await fetchCartLines();
  expect(lines?.map((line) => line.unavailable)).toEqual([true, false]);
});

it("loads how many of a product one order may hold", async () => {
  mocks.customerId.mockReturnValue(null);
  mocks.gql.mockResolvedValue({ getCartItems: items, addCartItem: items, updateCartItem: items, deleteCartItem: items });
  const replies = [await fetchCartLines(), await addCartItem("3", 1), await updateCartItem("1", "3", 1), await deleteCartItem("1")];
  for (const lines of replies) expect(lines?.[0].product.maxPerOrder).toBe(2);
  for (const [query] of mocks.gql.mock.calls) expect(query).toMatch(/\bmaxPerOrder\b/);
});
