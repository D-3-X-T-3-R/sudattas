# The version the shop's data was written by. MySQL cannot open data from a newer version, so
# never go back. Before going up: take a backup, and change .github/workflows/backend-ci.yml too.
FROM mysql:26.10.0

# The root password comes from DB_ROOT_PASSWORD in backend/.env, through docker-compose.yml.
ENV MYSQL_DATABASE=SUDATTAS

ADD sql_dump/01_schema.sql /docker-entrypoint-initdb.d/
# ADD sql_dump/backup.sql /docker-entrypoint-initdb.d/
# Remove this later
#ADD sql_dump/02_data.sql /docker-entrypoint-initdb.d/  

RUN chown -R mysql:mysql /docker-entrypoint-initdb.d/