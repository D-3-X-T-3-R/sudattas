Products can have up to 20 occasions. The admin selects checkboxes and can add a new
occasion without losing other selections. Selected names are normalized individually
and duplicates are removed.

Apply `2026-12-25_multiple_product_occasions.sql` before deploying the updated core,
GraphQL and frontend. It widens `Products.occasion` to TEXT without changing existing
values. New values are stored as a JSON array; legacy single-name values remain valid.
An explicit empty array clears the saved occasions, while an omitted field preserves
them during updates.

The GraphQL `occasions` field returns the selected names as an array. The existing
`occasion` field remains a readable comma-separated display value for compatibility.
Admin search and storefront filters match any individual selected occasion, rather
than treating the combined display text as a single occasion.

The Products entity was regenerated with SeaORM CLI 1.1.20 after the migration.
