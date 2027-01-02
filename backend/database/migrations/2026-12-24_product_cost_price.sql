-- Mandatory internal manufacturing cost; existing products start at zero.
SET @cost_column_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Products' AND COLUMN_NAME = 'cost_price_paise'
);
SET @cost_column_sql = IF(@cost_column_exists = 0,
    'ALTER TABLE Products ADD COLUMN cost_price_paise INT NOT NULL DEFAULT 0 AFTER price_paise',
    'SELECT 1');
PREPARE cost_column_statement FROM @cost_column_sql;
EXECUTE cost_column_statement;
DEALLOCATE PREPARE cost_column_statement;

UPDATE Products SET cost_price_paise = 0 WHERE cost_price_paise IS NULL;
ALTER TABLE Products MODIFY COLUMN cost_price_paise INT NOT NULL DEFAULT 0;
