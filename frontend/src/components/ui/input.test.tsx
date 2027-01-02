import { fireEvent, render, screen } from "@testing-library/react";
import { Input } from "./input";

it("shows an accessible error for a required blank field and clears it when corrected", () => {
  render(<Input aria-label="Name" required />);
  const input = screen.getByLabelText("Name");
  fireEvent.blur(input);
  expect(input).toHaveAttribute("aria-invalid", "true");
  expect(screen.getByRole("alert")).toHaveTextContent("required");
  fireEvent.change(input, { target: { value: "A name" } });
  expect(input).toHaveAttribute("aria-invalid", "false");
});

it("rejects fractional quantities and excessive decimal places", () => {
  render(<><Input aria-label="Quantity" inputMode="numeric" /><Input aria-label="Amount" inputMode="decimal" /></>);
  fireEvent.change(screen.getByLabelText("Quantity"), { target: { value: "1.5" } });
  fireEvent.blur(screen.getByLabelText("Quantity"));
  expect(screen.getByLabelText("Quantity")).toHaveAttribute("aria-invalid", "true");
  fireEvent.change(screen.getByLabelText("Amount"), { target: { value: "1.234" } });
  fireEvent.blur(screen.getByLabelText("Amount"));
  expect(screen.getByLabelText("Amount")).toHaveAttribute("aria-invalid", "true");
});
