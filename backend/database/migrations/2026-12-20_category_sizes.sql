-- NULL CategoryID means a shared size. A category with its own sizes uses that
-- set in the product editor; categories without their own sizes use shared sizes.
SET @size_category_exists = (
    SELECT COUNT(*) FROM information_schema.COLUMNS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Sizes' AND COLUMN_NAME = 'CategoryID'
);
SET @size_category_sql = IF(@size_category_exists = 0,
    'ALTER TABLE Sizes
    ADD COLUMN CategoryID BIGINT NULL DEFAULT NULL,
    ADD INDEX idx_sizes_category (CategoryID),
    ADD CONSTRAINT fk_sizes_category FOREIGN KEY (CategoryID)
        REFERENCES ProductCategories (CategoryID) ON DELETE SET NULL',
    'SELECT 1');
PREPARE size_category_statement FROM @size_category_sql;
EXECUTE size_category_statement;
DEALLOCATE PREPARE size_category_statement;

-- Keep existing size IDs and product variants intact. Existing blouse numbers can
-- be assigned to the blouse category if no other category currently uses them.
UPDATE Sizes s
JOIN (
    SELECT MIN(CategoryID) AS CategoryID FROM ProductCategories
    WHERE LOWER(TRIM(Name)) IN ('blouse', 'blouses')
) c ON c.CategoryID IS NOT NULL
SET s.CategoryID = c.CategoryID
WHERE s.CategoryID IS NULL
  AND TRIM(s.SizeName) IN ('32', '34', '36', '38', '40', '42', '44')
  AND NOT EXISTS (
      SELECT 1 FROM ProductVariants v
      JOIN Products p ON p.ProductID = v.ProductID
      WHERE v.SizeID = s.SizeID AND p.CategoryID <> c.CategoryID
  );

INSERT INTO Sizes (SizeName, CategoryID)
SELECT n.SizeName, c.CategoryID
FROM ProductCategories c
CROSS JOIN (
    SELECT '32' AS SizeName UNION ALL SELECT '34' UNION ALL SELECT '36'
    UNION ALL SELECT '38' UNION ALL SELECT '40' UNION ALL SELECT '42'
    UNION ALL SELECT '44'
) n
WHERE LOWER(TRIM(c.Name)) IN ('blouse', 'blouses')
  AND NOT EXISTS (
      SELECT 1 FROM Sizes s
      WHERE s.CategoryID = c.CategoryID AND TRIM(s.SizeName) = n.SizeName
  );
