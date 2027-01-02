// @vitest-environment node

vi.mock("server-only", () => ({}));
vi.mock("next/headers", () => ({
  headers: async () => new Headers({ "x-real-ip": "203.0.113.7" }),
}));
vi.mock("@/lib/telemetry-store", () => ({ appendTelemetryEvent: vi.fn() }));
vi.mock("@/lib/env/server", () => ({
  serverEnv: { INTERNAL_API_SECRET: "test-internal-secret" },
  graphqlBaseUrl: () => "http://backend.test",
}));

import { authOptions } from "@/lib/auth";

describe("Google sign-in", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("counts its backend calls against the visitor's own rate limit", async () => {
    const fetchMock = vi.fn(async (_url: string, init: RequestInit) => {
      const isSignUp = String(init.body).includes("createUser");
      return Response.json({ data: isSignUp ? { createUser: [{ userId: "7" }] } : {} });
    });
    vi.stubGlobal("fetch", fetchMock);
    const idToken = `header.${btoa(JSON.stringify({ sub: "google-sub" }))}.signature`;

    const signedIn = await authOptions.callbacks?.signIn?.({
      user: { id: "1", name: "Priya", email: "priya@example.invalid" },
      account: { provider: "google", type: "oauth", providerAccountId: "1", id_token: idToken },
    });

    expect(signedIn).toBe(true);
    const addresses = fetchMock.mock.calls.map(([, init]) =>
      new Headers(init.headers).get("x-real-ip")
    );
    expect(addresses).toEqual(["203.0.113.7", "203.0.113.7"]); // sign-up, admin check
  });
});
