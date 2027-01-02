import { expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ call: vi.fn<(...args: unknown[]) => Promise<{ data: object }>>(async () => ({ data: {} })) }));

vi.mock("@/lib/server-session-auth", () => ({
  requireAuthenticatedCustomerUserId: async () => "7",
  callGraphqlAsCustomer: mocks.call,
  apiError: vi.fn(),
  graphqlErrorToApiStatus: vi.fn(),
}));

import { GET, PATCH } from "@/app/api/account/cart/route";

it("asks which items can no longer be ordered, and for the limit per order", async () => {
  await GET();
  await PATCH(new Request("http://localhost/api/account/cart", {
    method: "PATCH",
    body: JSON.stringify({ cartId: "1", variantId: "3", quantity: 2 }),
  }));
  expect(mocks.call).toHaveBeenCalledTimes(2);
  for (const call of mocks.call.mock.calls) {
    expect(call[1]).toMatch(/\bunavailable\b/);
    expect(call[1]).toMatch(/\bmaxPerOrder\b/);
  }
});
