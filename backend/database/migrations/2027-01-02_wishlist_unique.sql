-- A product can be in a customer's wishlist only once. The oldest entry is kept.
-- The oldest is looked up first: MySQL 26.10 misses rows when a table is joined to itself with "<".
DELETE entry FROM Wishlist entry
JOIN (
    SELECT UserID, ProductID, MIN(WishlistID) AS WishlistID
    FROM Wishlist GROUP BY UserID, ProductID
) oldest ON oldest.UserID = entry.UserID AND oldest.ProductID = entry.ProductID
WHERE entry.WishlistID <> oldest.WishlistID;

SET @wishlist_unique_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Wishlist' AND INDEX_NAME = 'uq_wishlist_user_product'
);
SET @wishlist_unique_sql = IF(@wishlist_unique_exists = 0,
    'ALTER TABLE Wishlist ADD CONSTRAINT uq_wishlist_user_product UNIQUE (UserID, ProductID)',
    'SELECT 1');
PREPARE wishlist_unique_statement FROM @wishlist_unique_sql;
EXECUTE wishlist_unique_statement;
DEALLOCATE PREPARE wishlist_unique_statement;
