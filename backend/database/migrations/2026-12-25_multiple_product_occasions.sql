-- Store selected occasion names as a JSON array, preserving legacy single-name values.
ALTER TABLE Products MODIFY COLUMN occasion TEXT NULL;
