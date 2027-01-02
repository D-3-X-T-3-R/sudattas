# Migration + Rollback Rehearsal

This project currently maintains schema via SQL (`database/sql_dump/01_schema.sql`), so release safety requires explicit backup/restore rehearsal before production changes.

## Purpose

- Enforce reversible migration discipline.
- Prove rollback path works before deployment.
- Produce artifacts (backup + snapshots) for release review.

## Scripts

- PowerShell: `backend/scripts/rehearse-migration-rollback.ps1`
- Bash: `backend/scripts/rehearse-migration-rollback.sh`

The shop's own database is only read, to take the backup. Everything else happens in a throwaway
MySQL container that is deleted at the end, also when a step fails. Both scripts:

1. Create a DB backup (`backup-db.*`) in `database/db-backups/rehearsal/`.
2. Start the throwaway container and load the backup into it.
3. Capture a snapshot: a checksum of every table.
4. Optionally apply the SQL file.
5. Run smoke checks for critical tables.
6. Load the backup again, capture a second snapshot and compare the two.

`01_schema.sql` is the full schema, so it is applied to an empty database. Any other file is treated
as a migration and applied on top of the backed-up data. A table that a migration adds stays behind
after the rollback, because loading a backup does not remove it; the rehearsal then reports a difference.

## Usage

From `backend/`:

```powershell
.\scripts\rehearse-migration-rollback.ps1 -ApplySchema
```

```bash
./scripts/rehearse-migration-rollback.sh --apply-schema
```

Optional schema file override:

```powershell
.\scripts\rehearse-migration-rollback.ps1 -ApplySchema -SchemaFile .\database\migrations\next.sql
```

```bash
./scripts/rehearse-migration-rollback.sh --apply-schema --schema-file ./database/migrations/next.sql
```

## Undoing one migration

Every migration from 2027-01-02 on has a file with the same name in `database/rollbacks/` that takes
its table change back. Rows that the migration cleaned up, such as duplicates, only come back from a
backup.

1. Take a backup (`backup-db.*`).
2. Go back to the program version from before the migration. The newer one refuses to start without it.
3. Run the file from `database/rollbacks/`. With several, start with the newest.
4. Remove its line from the list of finished migrations, so that it runs again with the next update:

```sql
DELETE FROM schema_migrations WHERE file_name = '2027-01-02_wishlist_unique.sql';
```

## Preconditions

- MySQL Docker container `sudattas-mysql` is running.
- `backend/.env` contains valid `DATABASE_URL`.
- `backup-db.*` works locally.
- The `sudattas-mysql:local` image exists (built by `start-dev.*`).

## Release Gate Expectation

For schema-impacting releases:

- Rehearsal must complete with no snapshot diff (`pre == post` after restore).
- Keep generated artifacts in `database/db-backups/rehearsal/` for audit.
- If rehearsal fails, block release until root cause is fixed and rehearsal passes.

