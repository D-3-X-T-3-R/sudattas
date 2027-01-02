-- The business-settings group is stored atomically as JSON alongside existing settings.
-- Existing abandoned-cart keys and their values remain intact.
ALTER TABLE AppSettings MODIFY COLUMN setting_value TEXT NOT NULL;
-- The first core-service startup imports legacy environment values only when
-- business.settings is absent. Thereafter the saved database row is authoritative.
