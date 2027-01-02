import { fetchProductsList, fetchProductById } from "./admin-product-queries";
const mocks = vi.hoisted(() => ({ gql: vi.fn() }));
vi.mock("./graphql-client", () => ({ gqlAdmin: mocks.gql }));
const product = { productId: "3", name: "Saree", amountPaise: "150000", formatted: "₹1,500" };
beforeEach(() => mocks.gql.mockReset());
it("reads cost through the separate admin query and restores it for the edit form", async () => {
  mocks.gql.mockResolvedValueOnce({ searchProduct: [product] }).mockResolvedValueOnce({ adminProductCosts: [{ productId: "3", costPricePaise: "55000" }] });
  expect(await fetchProductById("3")).toMatchObject({ costPricePaise: "55000" });
  expect(mocks.gql.mock.calls[0][0]).not.toContain("costPricePaise");
  expect(mocks.gql.mock.calls[1][0]).toContain("adminProductCosts");
});
it("keeps zero cost and refuses an incomplete cost response", async () => {
  mocks.gql.mockResolvedValueOnce({ searchProduct: [product] }).mockResolvedValueOnce({ adminProductCosts: [{ productId: "3", costPricePaise: "0" }] });
  expect((await fetchProductsList({}))[0].costPricePaise).toBe("0");
  mocks.gql.mockResolvedValueOnce({ searchProduct: [product] }).mockResolvedValueOnce({ adminProductCosts: [] });
  await expect(fetchProductById("3")).rejects.toThrow("cost price");
});
