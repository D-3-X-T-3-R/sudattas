-- Product SEO fields: admin-editable meta title/description, distinct from the storefront's
-- product name/description which are copy, not tuned for search snippets. Nullable — when unset,
-- the storefront falls back to its existing generated title/description exactly as before.

SET @seo_fields_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Products' AND COLUMN_NAME = 'meta_title'
);
SET @seo_fields_sql = IF(@seo_fields_exists = 0,
    'ALTER TABLE Products
    ADD COLUMN meta_title VARCHAR(70) NULL DEFAULT NULL,
    ADD COLUMN meta_description VARCHAR(160) NULL DEFAULT NULL',
    'SELECT 1');
PREPARE seo_fields_statement FROM @seo_fields_sql;
EXECUTE seo_fields_statement;
DEALLOCATE PREPARE seo_fields_statement;
