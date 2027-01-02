const DEFAULT_BASE_BACKOFF_MS = 400;
const DEFAULT_JITTER_MAX_MS = 250;

export type RetryPolicy = {
  max429Retries?: number;
  maxNetworkRetries?: number;
  baseBackoffMs?: number;
  jitterMaxMs?: number;
  /** Use only for operations known to be safe to repeat after an ambiguous failure. */
  retryUnsafeMethod?: boolean;
};

function sleep(ms: number, signal?: AbortSignal | null): Promise<void> {
  return new Promise((resolve, reject) => {
    const abort = () => {
      clearTimeout(timer);
      reject(signal?.reason);
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", abort);
      resolve();
    }, ms);
    if (signal?.aborted) abort();
    else signal?.addEventListener("abort", abort, { once: true });
  });
}

export async function withRequestDeadline<T>(
  run: (signal: AbortSignal) => Promise<T>,
  parent?: AbortSignal | null,
  timeoutMs = 20_000,
): Promise<T> {
  const controller = new AbortController();
  const abort = () => controller.abort(parent?.reason);
  if (parent?.aborted) abort();
  else parent?.addEventListener("abort", abort, { once: true });
  const timer = setTimeout(() => controller.abort(new DOMException("The network request timed out.", "TimeoutError")), timeoutMs);
  try { return await run(controller.signal); } finally {
    clearTimeout(timer);
    parent?.removeEventListener("abort", abort);
  }
}

function parseRetryAfterMs(headerValue: string | null): number | null {
  if (!headerValue) return null;
  const asSeconds = Number.parseInt(headerValue, 10);
  if (Number.isFinite(asSeconds) && asSeconds > 0) return asSeconds * 1000;

  const asDate = Date.parse(headerValue);
  if (Number.isFinite(asDate)) {
    const delta = asDate - Date.now();
    if (delta > 0) return delta;
  }
  return null;
}

function jitteredBackoffMs(attempt: number, policy: RetryPolicy): number {
  const base = policy.baseBackoffMs ?? DEFAULT_BASE_BACKOFF_MS;
  const jitterMax = policy.jitterMaxMs ?? DEFAULT_JITTER_MAX_MS;
  const exp = base * 2 ** Math.max(0, attempt - 1);
  const jitter = Math.floor(Math.random() * jitterMax);
  return exp + jitter;
}

function shouldRetryNetworkError(error: unknown): boolean {
  if (!(error instanceof Error) || error.name === "AbortError") return false;
  if (error instanceof TypeError || error.name === "TimeoutError") return true;
  const m = error.message.toLowerCase();
  return (
    m.includes("fetch failed") ||
    m.includes("networkerror") ||
    m.includes("network error") ||
    m.includes("econnreset") ||
    m.includes("etimedout") ||
    m.includes("socket") ||
    m.includes("timeout")
  );
}

export async function fetchWithResilience(
  input: RequestInfo | URL,
  init: RequestInit,
  policy: RetryPolicy = {}
): Promise<Response> {
  const max429Retries = Math.max(0, policy.max429Retries ?? 1);
  const method = (init.method ?? (input instanceof Request ? input.method : "GET")).toUpperCase();
  const safeToRepeat = /^(GET|HEAD|OPTIONS)$/.test(method) || policy.retryUnsafeMethod;
  const maxNetworkRetries = safeToRepeat ? Math.max(0, policy.maxNetworkRetries ?? 1) : 0;
  let attempt429 = 0;
  let attemptNetwork = 0;

  while (true) {
    try {
      const response = await withRequestDeadline((signal) => fetch(input, { ...init, signal }), init.signal);
      if (response.status === 429 && attempt429 < max429Retries) {
        attempt429 += 1;
        const waitMs =
          parseRetryAfterMs(response.headers.get("retry-after")) ??
          jitteredBackoffMs(attempt429, policy);
        if (waitMs > 5_000) return response;
        await response.body?.cancel().catch(() => undefined);
        await sleep(waitMs, init.signal);
        continue;
      }
      return response;
    } catch (error) {
      if (init.signal?.aborted || !shouldRetryNetworkError(error) || attemptNetwork >= maxNetworkRetries) {
        throw error;
      }
      attemptNetwork += 1;
      await sleep(jitteredBackoffMs(attemptNetwork, policy), init.signal);
    }
  }
}

export function normalizeNetworkError(error: unknown, fallback = "Network request failed"): string {
  if (error instanceof Error) {
    const message = error.message?.trim();
    if (message) return message;
  }
  return fallback;
}
