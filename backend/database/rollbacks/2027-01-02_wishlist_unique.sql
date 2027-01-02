-- Allows the same product twice again. Entries that were removed do not come back.
-- The foreign key on UserID needs another index before this one goes.
SET @wishlist_user_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Wishlist' AND COLUMN_NAME = 'UserID'
      AND SEQ_IN_INDEX = 1 AND INDEX_NAME <> 'uq_wishlist_user_product'
);
SET @wishlist_user_sql = IF(@wishlist_user_exists = 0,
    'ALTER TABLE Wishlist ADD INDEX idx_wishlist_user (UserID)',
    'SELECT 1');
PREPARE wishlist_user_statement FROM @wishlist_user_sql;
EXECUTE wishlist_user_statement;
DEALLOCATE PREPARE wishlist_user_statement;

SET @wishlist_unique_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Wishlist' AND INDEX_NAME = 'uq_wishlist_user_product'
);
SET @wishlist_unique_sql = IF(@wishlist_unique_exists > 0,
    'ALTER TABLE Wishlist DROP INDEX uq_wishlist_user_product',
    'SELECT 1');
PREPARE wishlist_unique_statement FROM @wishlist_unique_sql;
EXECUTE wishlist_unique_statement;
DEALLOCATE PREPARE wishlist_unique_statement;
