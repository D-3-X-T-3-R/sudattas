import { gqlWithSession } from "./graphql-client";
import { fetchCategoriesWithSession } from "./storefront-queries";

vi.mock("./graphql-client", () => ({ gqlWithSession: vi.fn() }));

it("requests the saved category exchange flag through the guest-session query", async () => {
  const categories = [{ categoryId: "7", name: "Kurtis", exchangeEligible: false }];
  vi.mocked(gqlWithSession).mockResolvedValue({ searchCategory: categories });
  expect(await fetchCategoriesWithSession("guest-session")).toEqual(categories);
  expect(gqlWithSession).toHaveBeenCalledWith("guest-session", expect.stringContaining("categoryId name exchangeEligible"), {}, {});
});
