-- Catalogue labels use sentence case. Product titles, sizes and SKUs retain their case.
UPDATE ProductCategories SET Name = CONCAT(UPPER(LEFT(TRIM(Name), 1)), LOWER(SUBSTRING(TRIM(Name), 2)));
UPDATE Fabrics SET Name = CONCAT(UPPER(LEFT(TRIM(Name), 1)), LOWER(SUBSTRING(TRIM(Name), 2)));
UPDATE Weaves SET Name = CONCAT(UPPER(LEFT(TRIM(Name), 1)), LOWER(SUBSTRING(TRIM(Name), 2)));
UPDATE Occasions SET Name = CONCAT(UPPER(LEFT(TRIM(Name), 1)), LOWER(SUBSTRING(TRIM(Name), 2)));
UPDATE Colors SET ColorName = CONCAT(UPPER(LEFT(TRIM(ColorName), 1)), LOWER(SUBSTRING(TRIM(ColorName), 2)));
UPDATE ProductMoods SET MoodName = CONCAT(UPPER(LEFT(TRIM(MoodName), 1)), LOWER(SUBSTRING(TRIM(MoodName), 2)));
UPDATE Products SET
    Fabric = CONCAT(UPPER(LEFT(TRIM(Fabric), 1)), LOWER(SUBSTRING(TRIM(Fabric), 2))),
    Weave = CONCAT(UPPER(LEFT(TRIM(Weave), 1)), LOWER(SUBSTRING(TRIM(Weave), 2))),
    Occasion = CONCAT(UPPER(LEFT(TRIM(Occasion), 1)), LOWER(SUBSTRING(TRIM(Occasion), 2)));

INSERT INTO ProductCategories (Name)
SELECT requested.Name FROM (
    SELECT 'Mens kurta' AS Name UNION ALL SELECT 'Mens shirt'
    UNION ALL SELECT 'Mens jacket' UNION ALL SELECT 'Mens winterwear'
    UNION ALL SELECT 'Womens winterwear' UNION ALL SELECT 'Shrugs'
) requested
WHERE NOT EXISTS (
    SELECT 1 FROM ProductCategories existing
    WHERE LOWER(TRIM(existing.Name)) = LOWER(requested.Name)
);
