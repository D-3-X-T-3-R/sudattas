# Installing and updating the production server

Everything except the storefront runs in Docker: MySQL, Redis, ntfy, Core Operations, GraphQL and
Caddy. The server needs Docker with the Compose plugin and git. It does not need Rust.

On a development PC, use `start-dev.sh` or `start-dev.ps1` instead. Never run those on the server:
they rebuild source code and make a test copy of the database.

## First install

1. Clone the repository and go to `backend/`.
2. Copy `.env.example` to `.env` and replace every placeholder with a real value. For the server:

   ```env
   APP_ENV=production
   SITE_ADDRESS=<your domain>
   CADDY_HTTP_PUBLISH=80:80
   CADDY_HTTPS_PUBLISH=443:443
   ALLOWED_ORIGINS=https://<your domain>
   STOREFRONT_URL=https://<your domain>
   DB_APP_USER=shop_app
   DB_APP_PASSWORD=<a new password>
   NTFY_SITE_ADDRESS=https://alerts.<your domain>
   EMAIL_PROVIDER=resend
   RESEND_API_KEY=<from resend.com>
   EMAIL_FROM="<shop name> <orders@your domain>"
   ```

   Use the same password in `DB_ROOT_PASSWORD` and `DATABASE_URL`, with letters and digits only.
   `DB_APP_USER` is the account the site uses. The script makes it, and it can only read and write
   rows. Give it a different password, also with letters and digits only.

   If a setting the site needs is missing, Core Operations or GraphQL does not start. The name of the
   setting is in `docker compose logs --tail 100 core_operations graphql`.
3. Add a DNS record for `alerts.<your domain>` that points to the server, like the one for the main
   domain. In the ntfy app on your phone, use `https://alerts.<your domain>` as the server address.
   The users and the token for ntfy are made once, as described in `.env.example`.
4. To bring an existing shop along, run `docker compose up -d mysql`, wait two
   minutes for MySQL to set itself up, and then run `bash ./restore-db.sh <backup file>`.
5. Run:

   ```bash
   bash ./start-server.sh
   ```

   On a Windows server, run `.\start-server.ps1`.

The first build compiles all the Rust code and takes a while. It needs a few GB of free memory.

Do not use a plain `docker compose up` instead. It does not apply the migrations, so Core Operations
refuses to start.

## Updating

```bash
git pull
bash ./start-server.sh
```

The script builds the new version while the old one keeps running, backs up the database, applies the
new migrations, switches over and waits until everything is healthy. The site is away only during
the switch.

If the script stops with an error:

| It stopped | What is running |
|---|---|
| while building or backing up | the old version, and nothing was changed |
| while applying migrations | the old version, possibly with some of the new migrations applied |
| because the new version is not healthy | the new version, if it runs at all. `git checkout` the version you had and run the script again |

Migrations are not undone automatically. To go back to the backup the script made, use
`bash ./restore-db.sh <backup file>`. Orders placed after the backup are then lost.

## Generated database code

The files in `core_db_entities/src/entity/` come from git. After a table change, they are rebuilt on
a development PC and committed together with the migration.
