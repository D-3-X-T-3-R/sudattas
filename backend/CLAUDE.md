# Backend rules

These apply to all work in `backend/`. Only the user can lift one, by naming it in their own message.

## Workflow

For every bug fix, feature and refactor, invoke these skills in this order:

1. `superpowers:systematic-debugging`: find the root cause before changing anything. For a feature or refactor, use it as soon as something fails unexpectedly.
2. `superpowers:test-driven-development`: write a test, watch it fail for the right reason, then write the smallest change that makes it pass. For a refactor, first make sure tests cover the current behaviour.
3. `superpowers:verification-before-completion`: run the checks below and read their output before saying anything is done.

Checks:

- `cargo fmt --all --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `./run_tests.sh` or `.\run_tests.ps1`: every suite except the end-to-end tests, against `TEST_DATABASE_URL`

Report failures and skipped checks as they are.

## Guardrails

- **Git:** never run `git commit`, `git push` or `git reset`. Leave changes unstaged in the working tree for the user to review. When asked for a commit message, give only the text.
- **Servers and containers:** never start dev or production servers in the background, or Docker containers. That includes `start-dev.*`, `start-server.*` and `run_e2e_local.*`; ask the user to run them.
- **Database:** never connect to `DATABASE_URL`, staging or production. Use `TEST_DATABASE_URL`, from the shell or `backend/.env`; its database name must contain `TEST` or `CLONED`. If it is missing or unreachable, mock the database. Never fall back to `DATABASE_URL`.
- **Third-party services:** mock every external API, including Razorpay, Shiprocket, email, push messages, Google and Twilio. `core_operations/tests/local_providers/` has local stand-ins for Razorpay and Shiprocket. Leave `RUN_LIVE_LOGISTICS_TESTS` and `RUN_RAZORPAY_SANDBOX` off.
- **Secrets:** never print or copy values from `.env`.

## Code

- **Thin handlers:** GraphQL resolvers, HTTP routes and gRPC methods check access, validate input, call the business logic and map the result. Business rules, SQL and provider calls belong in `core_operations`, in `handlers/`, `procedures/` or `services/`.
- **Validate at the boundary:** check required fields, ranges, lengths and formats before any write or provider call. Take the customer's identity from the session, never from the request, and check that they own the record. `core_operations` must also enforce every rule that protects money, stock or access.
- **Consistent errors:**
  - In `core_operations`, return a `tonic::Status` with the code that fits, such as `invalid_argument`, `not_found`, `permission_denied` or `failed_precondition`. Use `map_db_error_to_status` for database errors.
  - In `graphql`, convert with `resolvers::error::map_err` and return `GqlError`. Never send raw database or provider errors to clients.
  - No `unwrap()`, `expect()` or `panic!` on input, database results or provider replies outside tests. Don't drop an error silently.
