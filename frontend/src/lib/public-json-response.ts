import { createHash } from "node:crypto";
import { NextResponse } from "next/server";

/** Validators describe actual public bytes, never account data or invented update dates. */
export function publicJsonResponse(payload: unknown, request: Request): NextResponse {
  const body = JSON.stringify(payload);
  const etag = `W/"${createHash("sha256").update(body).digest("hex")}"`;
  const headers = {
    "ETag": etag,
    "Cache-Control": "public, max-age=0, s-maxage=60, stale-while-revalidate=30, no-transform",
    "Content-Type": "application/json; charset=utf-8",
  };
  const candidates = request.headers.get("if-none-match")?.split(",").map(value => value.trim().replace(/^W\//, "")) ?? [];
  const unchanged = candidates.includes("*") || candidates.includes(etag.replace(/^W\//, ""));
  return new NextResponse(unchanged ? null : body, { status: unchanged ? 304 : 200, headers });
}
