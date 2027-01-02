# Configuration & Deployment

## Environment variables

See [.env.example](.env.example) for the full list of required and optional variables (database, gRPC, OAuth, Redis, R2, GraphQL bind address, logging).

**Production:** Do not use example or default secrets in production. Override all sensitive values via environment variables or a secret manager (e.g. Kubernetes secrets, AWS Secrets Manager). The values in `.env.example` are placeholders only.

### Admin authorization (GraphQL resolver layer)

- `ADMIN_ALLOWED_USER_IDS`: comma-separated JWT user ids allowed to execute admin-only GraphQL operations.
- Empty or unset means no backend admin privileges are granted.
- This is an explicit temporary allowlist control until role-based backend authorization is fully wired through `user_roles`.

### Unpaid order hold

- **Admin > Settings > Business settings > Unpaid order hold (minutes)** (default `30`, range `5`–`1440`): how long an unpaid online order keeps its stock reserved. `UNPAID_ORDER_HOLD_MINUTES` is only read when no business settings have been saved yet; see [business settings](docs/business-settings.md). When it ends, the expiry worker cancels the order, returns the stock and puts the items back in the customer's bag. The website closes the Razorpay window at the same time. Changing it affects new orders only.
- Before releasing stock, the worker asks Razorpay whether the order was paid. A captured payment confirms the order. An authorised payment keeps the stock for up to 24 more hours, and an unreachable Razorpay for up to 60 more minutes.
- A payment that arrives after the stock was released is marked `needs_review` for a manual refund or fulfilment.
- The worker is controlled by `STALE_ORDER_EXPIRY_DISABLE_WORKER`, `STALE_ORDER_EXPIRY_POLL_INTERVAL_SEC` (default `60`) and `STALE_ORDER_EXPIRY_BATCH_LIMIT` (default `25`).

## Production server

Install and update it with `start-server.sh`: see [docs/SERVER_SETUP.md](docs/SERVER_SETUP.md).

## Health endpoints (GraphQL service)

For orchestrators (e.g. Kubernetes):

- **Liveness — `GET /`**  
  Returns 200 if the process is running. Use for restart decisions (e.g. `livenessProbe`). No dependency checks.

- **Readiness — `GET /ready`**  
  Returns 200 if the service can serve traffic: checks gRPC backend (and thus DB, via the gRPC Readiness RPC) and, if `REDIS_URL` is set, Redis. Returns 503 if any configured check fails. Use for traffic routing (e.g. `readinessProbe`) so the pod is not sent requests until dependencies are up.

### Rollout gating order (backend -> frontend)

- Deploy or restart backend services first (`core_operations`, `graphql`, Redis/MySQL dependencies).
- Gate traffic shift on `GET /ready` returning 200 for GraphQL.
- Only after backend readiness is green, deploy/shift frontend (Next.js) traffic.
- If backend readiness is red, block frontend rollout and keep prior frontend serving.

## Bind addresses

- **GraphQL:** `GRAPHQL_LISTEN_ADDR` (default `0.0.0.0:8080`).
- **gRPC (core_operations):** `GRPC_SERVER` (default `127.0.0.1:50051`; any other address needs `GRPC_AUTH_TOKEN`). Docker Compose sets `0.0.0.0` inside its own network.

## Metrics and resilience

- **Prometheus:** `GET /metrics` — scrape endpoint for request counts and latency. See [RESILIENCE.md](RESILIENCE.md) for rate limiting, gRPC timeouts/retries/circuit breaker, and webhooks.
- If GraphQL is behind a trusted proxy/app server, set `RATE_LIMIT_TRUST_PROXY_HEADERS=true` so rate limiting keys on end-user IP (`X-Forwarded-For` / `X-Real-Ip`) instead of the proxy socket IP.

## Webhook endpoints (GraphQL service)

- **Razorpay webhook:** `POST /wheresthemoney/razorpay`  
  Requires valid `x-razorpay-signature` when `RAZORPAY_WEBHOOK_SECRET` is set.
- **Shiprocket webhook:** `POST /blastoff/parcelupdate`  
  Set `SHIPROCKET_WEBHOOK_SECRET` and send it as `x-shiprocket-token`.

## Cross-layer route contract

Frontend and backend boundary rules are documented in [`../docs/CROSS_LAYER_CONTRACT.md`](../docs/CROSS_LAYER_CONTRACT.md).
Staging/production security parity rules are documented in [`../docs/STAGING_PRODUCTION_PARITY.md`](../docs/STAGING_PRODUCTION_PARITY.md).

This includes:

- Route families (`public storefront`, `authenticated customer`, `admin`)
- Header ownership and forbidden browser credential patterns
- Idempotency requirements for money-moving flows
- Expected frontend-consumed error shape targets
