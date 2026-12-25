import { afterEach, describe, expect, it, vi } from "vitest";
import { fetchWithResilience } from "./network-resilience";

afterEach(() => vi.unstubAllGlobals());

describe("network recovery", () => {
  it.each(["Failed to fetch", "Load failed", "NetworkError when attempting to fetch resource."])(
    "retries safe requests for %s", async (message) => {
      const fetch = vi.fn().mockRejectedValueOnce(new TypeError(message)).mockResolvedValueOnce(new Response("ok"));
      vi.stubGlobal("fetch", fetch);
      const result = await fetchWithResilience("https://example.test", {}, { baseBackoffMs: 0, jitterMaxMs: 0 });
      expect(await result.text()).toBe("ok");
      expect(fetch).toHaveBeenCalledTimes(2);
    },
  );

  it("does not replay a mutation when the outcome is uncertain", async () => {
    const fetch = vi.fn().mockRejectedValue(new TypeError("Load failed"));
    vi.stubGlobal("fetch", fetch);
    await expect(fetchWithResilience("https://example.test", { method: "POST" })).rejects.toThrow("Load failed");
    expect(fetch).toHaveBeenCalledTimes(1);
  });
});
