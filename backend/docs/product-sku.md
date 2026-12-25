New products use `SDB_C<CATEGORY ID>_<COST CODE>_<PRODUCT CODE>`.

- Category ID comes from the existing category record, padded to at least three digits.
- The cost code is the cost in rupees divided by ten, rounded **up**, and padded to four
  digits. ₹550 becomes `0055`; ₹551 and ₹550.01 become `0056`; ₹12,000 becomes `1200`.
  A four-digit cost code supports costs from zero through ₹99,990. Exact manufacturing
  cost remains unchanged in `Products.cost_price_paise`.
- The admin supplies a product code containing 1–64 letters/numbers. It is trimmed and
  normalized to uppercase. Example: `SDB_C003_0056_A1042`.

The frontend displays a preview. The core service generates the persisted value and
the existing unique SKU index rejects duplicates. Clients cannot supply an arbitrary
full SKU when creating a product.

Existing identifiers, including legacy SKUs, stay unchanged on updates to category,
cost, name or other product details. An existing product without a SKU can receive one
by providing its product code. The backend locks that row before assigning the missing
identifier and rejects attempts to replace an already assigned SKU.

Because these SKUs contain an internal cost code, GraphQL returns the SKU only for
admin requests, including nested product data in carts, wishlists, images and orders.
Search by SKU is admin-only. New cost-coded SKUs are replaced with public references
in public image filenames and carrier documents. Legacy image objects are not renamed.

No new database column or category-code mapping is needed. Deploy the frontend,
GraphQL service and core service together after the cost-price migration.
