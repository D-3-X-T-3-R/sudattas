Products store the internal manufacturing cost in `Products.cost_price_paise`, an
integer number of paise. The column is NOT NULL with a default of zero. Migration
`2026-12-24_product_cost_price.sql` fills existing products with zero and can be
applied repeatedly without resetting a subsequently entered cost.

Apply the migration before deploying the updated core service. Deploy core, GraphQL,
and frontend together: create/update product requests now require an explicit cost.
The admin enters rupees (up to two decimals) in the Basic section; the frontend
converts to paise. Zero is valid; missing, negative and overflowing values are rejected
by both the form and backend.

Cost reads use the separate `adminProductCosts` query, which requires admin
authorization. Public GraphQL Product fields and the shared gRPC ProductResponse
contain no cost field. This also excludes costs from customer cart, checkout,
order and storefront product responses. Existing SKUs remain unchanged; new SKU
generation is described in [product-sku.md](product-sku.md).

The Products entity was regenerated with SeaORM CLI 1.1.20 after the migration;
protobuf output is regenerated from the proto sources by the Rust build.
