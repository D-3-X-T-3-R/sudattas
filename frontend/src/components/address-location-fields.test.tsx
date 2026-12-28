import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import { useState } from "react";
import { AddressLocationFields } from "./address-location-fields";
import { PhoneNumberInput } from "./phone-number-input";
import { addressInputSchema, requiredPhoneSchema } from "@/lib/validation-schemas";

function AddressForm() {
  const [value, setValue] = useState({ postalCode: "", stateRegion: "", city: "", country: "India" });
  return <AddressLocationFields value={value} onChange={setValue} idPrefix="test" />;
}

afterEach(() => vi.unstubAllGlobals());

it("fills state and city after a complete pincode and keeps location inputs in the requested order", async () => {
  const fetchMock = vi.fn().mockResolvedValue({ ok: true, json: async () => ({ state: "Karnataka", city: "Bangalore", cities: ["Bangalore"] }) });
  vi.stubGlobal("fetch", fetchMock);
  const { container } = render(<AddressForm />);
  fireEvent.change(screen.getByLabelText("Pincode"), { target: { value: "560" } });
  expect(fetchMock).not.toHaveBeenCalled();
  fireEvent.change(screen.getByLabelText("Pincode"), { target: { value: "560001" } });
  await waitFor(() => expect(screen.getByLabelText("City")).toHaveValue("Bangalore"));
  expect(screen.getByLabelText("State / region")).toHaveValue("Karnataka");
  expect(Array.from(container.querySelectorAll("input, select")).map(el => el.id)).toEqual([
    "test-postal-code", "test-state", "test-city", "test-country",
  ]);
});

it("allows manual state and city selection when lookup fails", async () => {
  vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("offline")));
  render(<AddressForm />);
  fireEvent.change(screen.getByLabelText("Pincode"), { target: { value: "560001" } });
  await screen.findByText(/lookup unavailable/i);
  fireEvent.change(screen.getByLabelText("State / region"), { target: { value: "Karnataka" } });
  fireEvent.change(screen.getByLabelText("City"), { target: { value: "Bengaluru" } });
  expect(screen.getByLabelText("City")).toHaveValue("Bengaluru");
});

it("rejects overlong phones in shared validation and explains the error inline", () => {
  const phone = "9".repeat(30);
  expect(requiredPhoneSchema.safeParse(phone).success).toBe(false);
  expect(requiredPhoneSchema.safeParse("+91 98765 43210").success).toBe(true);
  expect(addressInputSchema.safeParse({ recipientName: "Test", phoneNumber: phone, country: "India", stateRegion: "Karnataka", city: "Bengaluru", postalCode: "560001", road: "MG Road" }).success).toBe(false);
  render(<PhoneNumberInput id="phone" aria-label="Phone" value={phone} readOnly />);
  expect(screen.getByLabelText("Phone")).toHaveAttribute("aria-invalid", "true");
  expect(screen.getByText(/10 to 15 digits/)).toBeInTheDocument();
});
