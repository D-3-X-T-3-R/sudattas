import { encodeOccasions, occasionValues, productOccasions } from "./product-occasions";

it("preserves legacy single labels and normalizes each selected occasion", () => {
  expect(occasionValues("Wedding")).toEqual(["Wedding"]);
  expect(occasionValues('["wEDDING","FESTIVE","Wedding"]')).toEqual(["Wedding", "Festive"]);
  expect(occasionValues("Festive, Wedding")).toEqual(["Festive, wedding"]);
  expect(productOccasions({ occasion: "Wedding, Festive", occasions: ["Wedding", "Festive"] })).toEqual(["Wedding", "Festive"]);
});

it("round-trips multiple values and an empty selection without splitting comma-containing labels", () => {
  expect(occasionValues(encodeOccasions(["Wedding", "Festive, evening"]))).toEqual(["Wedding", "Festive, evening"]);
  expect(encodeOccasions([])).toBe("[]");
  expect(occasionValues("[]")).toEqual([]);
});
