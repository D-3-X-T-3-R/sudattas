import { act, renderHook, waitFor } from "@testing-library/react";
import { useStorefrontWishlist } from "../use-storefront-wishlist";
import type { Product } from "@/lib/schemas";

const { request } = vi.hoisted(() => ({ request: vi.fn() }));
vi.mock("@/lib/api-envelope", () => ({ fetchApiEnvelope: request }));

it("serializes a product's writes and keeps the latest choice after an older failure", async () => {
  let failFirst!: (error: Error) => void;
  const first = new Promise((_, reject) => { failFirst = reject; });
  request.mockResolvedValueOnce([]).mockReturnValueOnce(first).mockResolvedValue(true);
  const showToast = vi.fn();
  const announce = vi.fn();
  const product = { id: "101" } as Product;
  const { result } = renderHook(() => useStorefrontWishlist({ status: "authenticated", showToast, announce }));
  await waitFor(() => expect(request).toHaveBeenCalledTimes(1));
  await act(async () => { result.current.toggleWish(product); });
  await act(async () => { result.current.toggleWish(product); });
  await act(async () => { result.current.toggleWish(product); });
  expect(request).toHaveBeenCalledTimes(2);
  await act(async () => { failFirst(new Error("Network failure")); });
  await waitFor(() => expect(request).toHaveBeenCalledTimes(4));
  expect(request.mock.calls.slice(1).map(([, init]) => init.method)).toEqual(["POST", "DELETE", "POST"]);
  expect(result.current.wishlist["101"]).toBe(true);
  expect(showToast).not.toHaveBeenCalledWith(expect.objectContaining({ description: expect.stringMatching(/Could not update/) }));
});

it.each([[false, 0], [true, 1]])("confirms with a message only for reduced motion (%s)", async (reduced, messages) => {
  vi.stubGlobal("matchMedia", () => ({ matches: reduced }));
  const showToast = vi.fn();
  const announce = vi.fn();
  const { result } = renderHook(() => useStorefrontWishlist({ status: "unauthenticated", showToast, announce }));
  await act(async () => { result.current.toggleWish({ id: "101" } as Product); });
  expect(announce).toHaveBeenCalledWith("Added to wishlist.");
  expect(showToast).toHaveBeenCalledTimes(messages);
  vi.unstubAllGlobals();
});
