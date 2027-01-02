-- Removes the limit, and with it the numbers that were entered.
SET @order_limit_check_exists = (
    SELECT COUNT(*) FROM information_schema.TABLE_CONSTRAINTS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Products' AND CONSTRAINT_NAME = 'chk_products_max_per_order'
);
SET @order_limit_check_sql = IF(@order_limit_check_exists > 0,
    'ALTER TABLE Products DROP CHECK chk_products_max_per_order',
    'SELECT 1');
PREPARE order_limit_check_statement FROM @order_limit_check_sql;
EXECUTE order_limit_check_statement;
DEALLOCATE PREPARE order_limit_check_statement;

SET @order_limit_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Products' AND COLUMN_NAME = 'max_per_order'
);
SET @order_limit_sql = IF(@order_limit_exists > 0,
    'ALTER TABLE Products DROP COLUMN max_per_order',
    'SELECT 1');
PREPARE order_limit_statement FROM @order_limit_sql;
EXECUTE order_limit_statement;
DEALLOCATE PREPARE order_limit_statement;
