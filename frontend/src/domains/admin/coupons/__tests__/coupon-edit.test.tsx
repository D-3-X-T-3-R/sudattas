import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import AdminCouponsPage from "@/app/imtheboss/coupons/page";
import { fetchCouponsAdmin, updateCouponAdmin, type AdminCouponRow } from "@/lib/admin-coupons";
import { couponStatusLabel } from "@/lib/coupon-label";

vi.mock("@/lib/admin-coupons", () => ({
  createCouponAdmin: vi.fn(), deleteCouponAdmin: vi.fn(), fetchCouponsAdmin: vi.fn(),
  updateCouponAdmin: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("@/components/admin/admin-page-shell", () => ({ AdminPageShell: ({ children }: { children: React.ReactNode }) => <div>{children}</div> }));

const coupon: AdminCouponRow = {
  couponId: "7", code: "THANKS", discountType: "percentage", discountValue: 15, minOrderValuePaise: null, maxDiscountPaise: null,
  usageLimit: 100, usageCount: 4, maxUsesPerCustomer: 1, firstOrderOnly: false, minDeliveredOrders: null,
  status: "active", startsAt: "2026-01-01T00:00:00Z", endsAt: "2026-02-01T00:00:00Z",
};

beforeEach(() => {
  vi.mocked(updateCouponAdmin).mockClear();
  vi.mocked(fetchCouponsAdmin).mockResolvedValue([coupon]);
});

async function openEdit() {
  const user = userEvent.setup();
  render(<QueryClientProvider client={new QueryClient()}><AdminCouponsPage /></QueryClientProvider>);
  await user.click(await screen.findByRole("button", { name: "Edit coupon THANKS" }));
  return { user, dialog: screen.getByRole("dialog", { name: "Edit THANKS" }) };
}

it("calls an active coupon expired once its end date has passed", () => {
  const before = Date.parse("2026-01-31T00:00:00Z");
  expect(couponStatusLabel(coupon, before)).toBe("active");
  expect(couponStatusLabel(coupon, Date.parse("2026-02-02T00:00:00Z"))).toBe("expired");
  expect(couponStatusLabel({ status: "active", endsAt: null })).toBe("active");
  expect(couponStatusLabel({ ...coupon, status: "inactive" })).toBe("inactive");
});

it("changes one limit, removes the other and leaves the end date alone", async () => {
  const { user } = await openEdit();
  await user.clear(screen.getByLabelText("Total uses"));
  await user.clear(screen.getByLabelText("Uses per customer"));
  await user.type(screen.getByLabelText("Uses per customer"), "3");
  await user.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() => expect(updateCouponAdmin).toHaveBeenCalledWith({ couponId: "7", usageLimit: 0, maxUsesPerCustomer: 3 }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
});

it("removes the end date, and explains a wrong value without saving", async () => {
  const { user, dialog } = await openEdit();
  await user.clear(within(dialog).getByLabelText(/^Total uses/));
  await user.type(within(dialog).getByLabelText(/^Total uses/), "1.5");
  await user.click(screen.getByRole("button", { name: "Save changes" }));
  expect(await within(dialog).findByText(/Total uses must be a whole number/)).toBeInTheDocument();
  expect(updateCouponAdmin).not.toHaveBeenCalled();
  await user.clear(within(dialog).getByLabelText(/^Total uses/));
  await user.clear(within(dialog).getByLabelText(/^Ends at/));
  await user.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() => expect(updateCouponAdmin).toHaveBeenCalledWith({ couponId: "7", usageLimit: 0, maxUsesPerCustomer: 1, endsAt: "" }));
});
