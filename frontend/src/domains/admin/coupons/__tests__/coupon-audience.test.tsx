import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { CouponCreateForm } from "@/domains/admin/coupons/components/coupon-create-form";
import { AvailableOffersList } from "@/domains/bag/components/available-offers-list";
import { createCouponAdmin } from "@/lib/admin-coupons";

vi.mock("@/lib/admin-coupons", () => ({ createCouponAdmin: vi.fn().mockResolvedValue(undefined) }));

beforeEach(() => vi.mocked(createCouponAdmin).mockClear());

async function fillForm() {
  const user = userEvent.setup();
  render(<QueryClientProvider client={new QueryClient()}><CouponCreateForm /></QueryClientProvider>);
  await user.type(screen.getByLabelText("Code"), "thanks");
  await user.type(screen.getByLabelText("Discount (%)"), "15");
  return user;
}

it("creates a first-order coupon", async () => {
  const user = await fillForm();
  await user.selectOptions(screen.getByLabelText("Who can use it"), "First order only");
  expect(screen.queryByLabelText("Delivered orders needed")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Create coupon" }));
  await waitFor(() => expect(createCouponAdmin).toHaveBeenCalledWith(
    expect.objectContaining({ code: "THANKS", firstOrderOnly: true, minDeliveredOrders: null })));
});

it("asks how many delivered orders a loyalty coupon needs", async () => {
  const user = await fillForm();
  await user.selectOptions(screen.getByLabelText("Who can use it"), "Loyal customers");
  expect(screen.getByRole("button", { name: "Create coupon" })).toBeDisabled();
  await user.type(screen.getByLabelText("Delivered orders needed"), "5");
  await user.click(screen.getByRole("button", { name: "Create coupon" }));
  await waitFor(() => expect(createCouponAdmin).toHaveBeenCalledWith(
    expect.objectContaining({ firstOrderOnly: false, minDeliveredOrders: 5 })));
});

it("tells customers why an offer is theirs", async () => {
  const user = userEvent.setup();
  const base = { discountType: "percentage", discountValue: 15 };
  render(<AvailableOffersList isLoading={false} onSelect={() => {}} offers={[
    { ...base, couponId: "1", code: "WELCOME", firstOrderOnly: true, minOrderValuePaise: 200_000 },
    { ...base, couponId: "2", code: "THANKS", minDeliveredOrders: 5 },
  ]} />);
  await user.click(screen.getByRole("button", { name: "Check offers" }));
  expect(screen.getByText("on orders above ₹2,000 · First order only")).toBeInTheDocument();
  expect(screen.getByText("Thank you for your loyalty")).toBeInTheDocument();
});
