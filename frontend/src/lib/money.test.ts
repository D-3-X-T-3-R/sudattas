import { formatInrDisplay, formatInrFromPaise, formatProductPrice, rupeesInputToPaise } from "./money";

describe("price display grouping", () => {
  it.each([
    [0, "₹0.00"], [99999, "₹999.99"], [100000, "₹1,000.00"],
    [12345678, "₹1,23,456.78"], [-123456789, "-₹12,34,567.89"],
  ])("formats %s paise as %s", (paise, expected) => {
    expect(formatInrFromPaise(paise)).toBe(expected);
  });

  it("formats numeric product prices even when a legacy display string has no commas", () => {
    const product = { price: 125000, pricePaise: 12500000, priceFormatted: "₹125000.00" };
    expect(formatProductPrice(product)).toBe("₹1,25,000.00");
    expect(formatProductPrice({ price: 1234.56 })).toBe("₹1,234.56");
  });

  it.each(["₹125000.50", "INR 125000.50", "Rs. 125000.50", "₹1,25,000.50"])("normalizes %s", (value) => {
    expect(formatInrDisplay(value)).toBe("₹1,25,000.50");
  });

  it("preserves non-price labels and numeric conversion for form inputs", () => {
    expect(formatInrDisplay("N/A")).toBe("N/A");
    expect(rupeesInputToPaise("125000.50")).toBe(12500050);
  });
});
