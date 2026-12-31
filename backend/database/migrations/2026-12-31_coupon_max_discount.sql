-- Optional cap for percentage coupons, in paise. NULL means no cap, so existing coupons are unchanged.
SET @coupon_cap_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Coupons' AND COLUMN_NAME = 'max_discount_paise'
);
SET @coupon_cap_sql = IF(@coupon_cap_exists = 0,
    'ALTER TABLE Coupons ADD COLUMN max_discount_paise INT NULL COMMENT ''Percentage coupons only: the most one order can save'' AFTER min_order_value_paise',
    'SELECT 1');
PREPARE coupon_cap_statement FROM @coupon_cap_sql;
EXECUTE coupon_cap_statement;
DEALLOCATE PREPARE coupon_cap_statement;
