-- Allows two roles with the same name again. Copies that were merged do not come back.
SET @role_unique_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'UserRoles' AND INDEX_NAME = 'uq_user_roles_name'
);
SET @role_unique_sql = IF(@role_unique_exists > 0,
    'ALTER TABLE UserRoles DROP INDEX uq_user_roles_name',
    'SELECT 1');
PREPARE role_unique_statement FROM @role_unique_sql;
EXECUTE role_unique_statement;
DEALLOCATE PREPARE role_unique_statement;
