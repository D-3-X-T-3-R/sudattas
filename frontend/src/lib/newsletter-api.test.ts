import { describe, expect, it, vi } from "vitest";
vi.mock("@/lib/graphqlClient", () => ({
  gql: vi.fn(),
  GraphqlRequestError: class extends Error { constructor(message: string, public code: string) { super(message); } },
}));
import { gql, GraphqlRequestError } from "@/lib/graphqlClient";
import { subscribeToNewsletter } from "./newsletter-api";

describe("newsletter signup", () => {
  it("passes the honeypot to the server instead of relying on a client-only check", async () => {
    vi.mocked(gql).mockResolvedValueOnce({ subscribeNewsletter: true });
    await subscribeToNewsletter("shopper@example.com", "bot-filled");
    expect(gql).toHaveBeenCalledWith(expect.stringContaining("website: $website"), { email: "shopper@example.com", website: "bot-filled" });
  });
  it("shows an actionable message for server rate limits", async () => {
    vi.mocked(gql).mockRejectedValueOnce(new GraphqlRequestError("Rate limited", "ResourceExhausted"));
    await expect(subscribeToNewsletter("shopper@example.com")).rejects.toThrow("Too many signup attempts");
  });
});
