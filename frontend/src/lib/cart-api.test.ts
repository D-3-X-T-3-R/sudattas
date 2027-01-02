import { beforeEach, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ gql: vi.fn(), customerId: vi.fn<() => string | null>() }));

vi.mock("@/lib/graphqlClient", () => ({ gql: mocks.gql }));
vi.mock("@/lib/authStore", () => ({ getAccessToken: () => null, getCustomerUserId: mocks.customerId }));
vi.mock("@/lib/session", () => ({
  ensureGuestSession: async () => "guest-1",
  getGuestSessionId: () => "guest-1",
}));

import { fetchCartLines } from "@/lib/cart-api";

const productDetails = [{ productId: "9", name: "Ivory Kurti", amountPaise: "10000", formatted: "100.00" }];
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
