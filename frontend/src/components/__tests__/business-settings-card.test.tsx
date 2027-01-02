import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { businessSettingsSchema } from "@/lib/business-settings";
import { BusinessSettingsCard } from "@/components/admin/business-settings-card";

const mocks = vi.hoisted(() => ({ fetch: vi.fn(), update: vi.fn() }));
vi.mock("@/lib/admin-app-settings", () => ({ fetchBusinessSettings: mocks.fetch, updateBusinessSettings: mocks.update }));
vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: vi.fn() }) }));
const settings = {
  cancelWindowHours: 12, unpaidOrderHoldMinutes: 30, returnWindowDays: 7, pickupDelayHours: 48, freeShippingThresholdMinor: 1500000,
  pickupLocation: "Primary", pickupPostcode: "700001", defaultWeightKg: 0.7,
  packageLengthCm: 10, packageBreadthCm: 10, packageHeightCm: 10, courierId: null,
  notificationEmails: ["owner@example.com"], storeDisplayName: "Store",
};
beforeEach(() => { mocks.fetch.mockResolvedValue(settings); mocks.update.mockReset(); mocks.update.mockImplementation(async value => value); });
function mount() {
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><BusinessSettingsCard /></QueryClientProvider>);
}
it("loads saved values, converts rupees to paise and saves notification recipients", async () => {
  mount();
  const threshold = await screen.findByLabelText(/Free shipping threshold/);
  expect(threshold).toHaveValue(15000);
  fireEvent.change(threshold, { target: { value: "2500.50" } });
  fireEvent.change(screen.getByLabelText(/Notification email/), { target: { value: "one@example.com, two@example.com" } });
  fireEvent.click(screen.getByRole("button", { name: "Save business settings" }));
  await waitFor(() => expect(mocks.update).toHaveBeenCalledWith(expect.objectContaining({ freeShippingThresholdMinor: 250050, notificationEmails: ["one@example.com", "two@example.com"] }), expect.anything()));
});
it("saves the unpaid order hold and rejects one that is too short", async () => {
  mount();
  const hold = await screen.findByLabelText(/Unpaid order hold/);
  expect(hold).toHaveValue(30);
  fireEvent.change(hold, { target: { value: "4" } });
  fireEvent.submit(hold.closest("form")!);
  expect(await screen.findByRole("alert")).toHaveTextContent("Unpaid order hold");
  expect(mocks.update).not.toHaveBeenCalled();
  fireEvent.change(hold, { target: { value: "45" } });
  fireEvent.click(screen.getByRole("button", { name: "Save business settings" }));
  await waitFor(() => expect(mocks.update).toHaveBeenCalledWith(expect.objectContaining({ unpaidOrderHoldMinutes: 45 }), expect.anything()));
});
it("uses 30 minutes for settings saved before the hold existed", () => {
  const older: Partial<typeof settings> = { ...settings };
  delete older.unpaidOrderHoldMinutes;
  expect(businessSettingsSchema.parse(older).unpaidOrderHoldMinutes).toBe(30);
});
it("focuses inconsistent pickup delay and does not save invalid policy", async () => {
  mount();
  const pickup = await screen.findByLabelText("Pickup delay (hours)");
  fireEvent.change(pickup, { target: { value: "2" } });
  fireEvent.click(screen.getByRole("button", { name: "Save business settings" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Pickup delay must be at least");
  expect(pickup).toHaveFocus();
  expect(mocks.update).not.toHaveBeenCalled();
});
