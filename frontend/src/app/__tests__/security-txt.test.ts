// @vitest-environment node
import { GET } from "@/app/.well-known/security.txt/route";

vi.mock("@/lib/site-url", () => ({ siteUrl: () => "https://example.com" }));

it("publishes an actionable contact with a current expiry and matching canonical URL", async () => {
  vi.useFakeTimers();
  try {
    vi.setSystemTime(new Date("2026-12-27T09:00:00Z"));
    const response = GET();
    const body = await response.text();
    expect(response.headers.get("content-type")).toBe("text/plain; charset=utf-8");
    expect(body).toContain("Contact: mailto:sudattasdesignerboutique@gmail.com\n");
    expect(body).toContain("Canonical: https://example.com/.well-known/security.txt\n");
    const expires = Date.parse(body.match(/^Expires: (.+)$/m)![1]);
    expect(expires - Date.now()).toBe(180 * 24 * 60 * 60 * 1000);
  } finally {
    vi.useRealTimers();
  }
});
