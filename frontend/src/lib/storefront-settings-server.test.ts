const mocks = vi.hoisted(() => ({ call: vi.fn() }));
vi.mock("server-only", () => ({}));
vi.mock("@/lib/server-session-auth", () => ({ callGraphqlAsInternalService: mocks.call }));
const settings = { cancelWindowHours: 18, returnWindowDays: 10, pickupDelayHours: 60, freeShippingThresholdMinor: 250000, storeDisplayName: "Saved store" };
beforeEach(() => { vi.resetModules(); mocks.call.mockReset(); });
afterEach(() => vi.restoreAllMocks());
it("reads saved policies and keeps the last valid settings during an outage", async () => {
  let now = 1000;
  vi.spyOn(Date, "now").mockImplementation(() => now);
  mocks.call.mockResolvedValueOnce({ data: { storefrontSettings: settings } }).mockRejectedValueOnce(new Error("offline"));
  const { getStorefrontSettings } = await import("./storefront-settings-server");
  expect(await getStorefrontSettings()).toEqual(settings);
  now += 6000;
  expect(await getStorefrontSettings()).toEqual(settings);
  expect(mocks.call).toHaveBeenCalledTimes(2);
});
it("fails an initial unavailable read rather than advertising a guessed policy", async () => {
  mocks.call.mockResolvedValue({ errors: [{ message: "unavailable" }] });
  const { getStorefrontSettings } = await import("./storefront-settings-server");
  await expect(getStorefrontSettings()).rejects.toThrow("temporarily unavailable");
});
it("rejects private fields in the public response", async () => {
  mocks.call.mockResolvedValue({ data: { storefrontSettings: { ...settings, notificationEmails: ["private@example.com"] } } });
  const { getStorefrontSettings } = await import("./storefront-settings-server");
  await expect(getStorefrontSettings()).rejects.toThrow();
});
