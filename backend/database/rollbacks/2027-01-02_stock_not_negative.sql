-- Allows stock below zero again. Numbers that were raised to zero stay at zero.
SET @stock_check_exists = (
    SELECT COUNT(*) FROM information_schema.TABLE_CONSTRAINTS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Inventory' AND CONSTRAINT_NAME = 'chk_inventory_not_negative'
);
SET @stock_check_sql = IF(@stock_check_exists > 0,
    'ALTER TABLE Inventory DROP CHECK chk_inventory_not_negative',
    'SELECT 1');
PREPARE stock_check_statement FROM @stock_check_sql;
EXECUTE stock_check_statement;
DEALLOCATE PREPARE stock_check_statement;
