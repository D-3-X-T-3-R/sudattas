import { render, screen } from "@testing-library/react";
import { AdminAmount } from "@/components/admin/admin-number";

it("groups admin prices even if an API provides an ungrouped display string", () => {
  const { rerender } = render(<AdminAmount paise="12500000" formatted="₹125000.00" />);
  expect(screen.getByText("₹1,25,000.00")).toBeInTheDocument();
  rerender(<AdminAmount formatted="INR 125000.00" />);
  expect(screen.getByText("₹1,25,000.00")).toBeInTheDocument();
});
