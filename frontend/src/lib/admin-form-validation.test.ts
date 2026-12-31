import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ADMIN_VALIDATED_INPUT_TYPES, validateAdminFormVariables, validatedRupeesToPaise, validatedWholeNumber } from "./admin-form-validation";
import { gqlAdmin } from "./graphqlAdmin";

const fetchMock = vi.hoisted(() => vi.fn());
vi.mock("./api-envelope", () => ({ fetchApiEnvelope: fetchMock }));

beforeEach(() => fetchMock.mockReset());

it.each(["-1", "1e3", "12.345", "Infinity", "", "1,200"])("rejects invalid raw money %s before conversion", value => {
  expect(() => validatedRupeesToPaise(value)).toThrow(/amount/i);
});

it("preserves exact paise and permits zero only where requested", () => {
  expect(validatedRupeesToPaise("12.34")).toBe(1234);
  expect(validatedRupeesToPaise("0", "Shipping", true)).toBe(0);
  expect(() => validatedRupeesToPaise("0")).toThrow();
  expect(() => validatedWholeNumber("1.5", "Quantity")).toThrow();
  expect(() => validatedWholeNumber("1e2", "Quantity")).toThrow();
});

it.each([
  ["UpdateUserInput", { userId: "1", fullName: "Test", phone: "9".repeat(30) }],
  ["NewRefund", { orderId: "1", gatewayRefundId: "refund_1", amountPaise: "-1" }],
  ["NewTransaction", { userId: "", amountPaise: "100", type: "payment" }],
  ["NewShippingMethod", { methodName: "Post", costPaise: "Infinity", estimatedDeliveryTime: "2 days" }],
  ["NewInventoryLog", { variantId: "1", changeQuantity: "1.5", reason: "Stock" }],
  ["SendNewsletterCampaignInput", { subject: "News", bodyText: "Hello", ctaLabel: "Open", ctaUrl: "javascript:alert(1)" }],
  ["CreateCouponInput", { code: "SAVE", discountType: "fixed_amount", discountValue: 100, maxDiscountPaise: 100, startsAt: "2026-01-01T00:00:00Z" }],
  ["CreateCouponInput", { code: "SAVE", discountType: "percentage", discountValue: 10, firstOrderOnly: true, minDeliveredOrders: 5, startsAt: "2026-01-01T00:00:00Z" }],
  ["CreateCouponInput", { code: "SAVE", discountType: "percentage", discountValue: 101, startsAt: "2026-01-01T00:00:00Z" }],
  ["CreateCouponInput", { code: "SAVE", discountType: "percentage", discountValue: 10, startsAt: "2026-01-02T00:00:00Z", endsAt: "2026-01-01T00:00:00Z" }],
])("blocks invalid %s before making a network request", async (type, input) => {
  await expect(gqlAdmin(`mutation Save($input: ${type}!) { save(input: $input) }`, { input })).rejects.toThrow();
  expect(fetchMock).not.toHaveBeenCalled();
});

it("permits partial search filters and valid mutations", async () => {
  expect(() => validateAdminFormVariables("query Search($input: SearchUser!) { searchUser(input: $input) { userId } }", { input: { phone: "98" } })).not.toThrow();
  fetchMock.mockResolvedValue({ createTransaction: [] });
  await gqlAdmin("mutation Save($input: NewTransaction!) { createTransaction(input: $input) { transactionId } }", { input: { userId: "1", amountPaise: "1234", type: "payment" } });
  expect(fetchMock).toHaveBeenCalledOnce();
});

it("covers every editable admin input type declared by the current API clients", () => {
  const directory = join(process.cwd(), "src/lib");
  const types = new Set<string>();
  for (const file of readdirSync(directory).filter(file => /^admin-.*\.ts$/.test(file) && !file.includes(".test."))) {
    for (const match of readFileSync(join(directory, file), "utf8").matchAll(/\$\w+\s*:\s*(\w+)/g)) {
      if (!/^(Search|Get|Delete)/.test(match[1]) && !["String", "Int", "Boolean"].includes(match[1])) types.add(match[1]);
    }
  }
  expect([...types].filter(type => !ADMIN_VALIDATED_INPUT_TYPES.includes(type))).toEqual([]);
});
