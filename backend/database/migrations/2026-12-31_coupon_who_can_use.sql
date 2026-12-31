-- Who may use a coupon, judged per account. Defaults mean "everyone", so existing coupons are unchanged.
SET @coupon_first_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Coupons' AND COLUMN_NAME = 'first_order_only'
);
SET @coupon_first_sql = IF(@coupon_first_exists = 0,
    'ALTER TABLE Coupons ADD COLUMN first_order_only TINYINT(1) NOT NULL DEFAULT 0 COMMENT ''1 = only accounts with no earlier order'' AFTER max_uses_per_customer',
    'SELECT 1');
PREPARE coupon_first_statement FROM @coupon_first_sql;
EXECUTE coupon_first_statement;
DEALLOCATE PREPARE coupon_first_statement;

SET @coupon_loyal_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Coupons' AND COLUMN_NAME = 'min_delivered_orders'
);
SET @coupon_loyal_sql = IF(@coupon_loyal_exists = 0,
    'ALTER TABLE Coupons ADD COLUMN min_delivered_orders INT NULL COMMENT ''If set, only accounts with at least this many delivered orders'' AFTER first_order_only',
    'SELECT 1');
PREPARE coupon_loyal_statement FROM @coupon_loyal_sql;
EXECUTE coupon_loyal_statement;
DEALLOCATE PREPARE coupon_loyal_statement;
