-- Most pieces of a product that a customer may buy in one order. NULL means no limit.
SET @order_limit_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Products' AND COLUMN_NAME = 'max_per_order'
);
SET @order_limit_sql = IF(@order_limit_exists = 0,
    'ALTER TABLE Products ADD COLUMN max_per_order INT NULL COMMENT ''Most pieces per order, all sizes and colours together; NULL = no limit''',
    'SELECT 1');
PREPARE order_limit_statement FROM @order_limit_sql;
EXECUTE order_limit_statement;
DEALLOCATE PREPARE order_limit_statement;

SET @order_limit_check_exists = (
    SELECT COUNT(*) FROM information_schema.TABLE_CONSTRAINTS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Products' AND CONSTRAINT_NAME = 'chk_products_max_per_order'
);
SET @order_limit_check_sql = IF(@order_limit_check_exists = 0,
    'ALTER TABLE Products ADD CONSTRAINT chk_products_max_per_order CHECK (max_per_order >= 1)',
    'SELECT 1');
PREPARE order_limit_check_statement FROM @order_limit_check_sql;
EXECUTE order_limit_check_statement;
DEALLOCATE PREPARE order_limit_check_statement;
