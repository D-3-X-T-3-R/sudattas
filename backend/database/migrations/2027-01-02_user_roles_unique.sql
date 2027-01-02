-- Every role exists once. Users of a copy move to the oldest role with the same name.
UPDATE Users u
JOIN UserRoles copy ON copy.RoleID = u.role_id
JOIN (SELECT RoleName, MIN(RoleID) AS RoleID FROM UserRoles GROUP BY RoleName) kept
  ON kept.RoleName = copy.RoleName
SET u.role_id = kept.RoleID
WHERE u.role_id <> kept.RoleID;

-- The oldest is looked up first: MySQL 26.10 misses rows when a table is joined to itself with "<".
DELETE copy FROM UserRoles copy
JOIN (SELECT RoleName, MIN(RoleID) AS RoleID FROM UserRoles GROUP BY RoleName) kept
  ON kept.RoleName = copy.RoleName
WHERE copy.RoleID <> kept.RoleID;

SET @role_unique_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'UserRoles' AND INDEX_NAME = 'uq_user_roles_name'
);
SET @role_unique_sql = IF(@role_unique_exists = 0,
    'ALTER TABLE UserRoles ADD CONSTRAINT uq_user_roles_name UNIQUE (RoleName)',
    'SELECT 1');
PREPARE role_unique_statement FROM @role_unique_sql;
EXECUTE role_unique_statement;
DEALLOCATE PREPARE role_unique_statement;
