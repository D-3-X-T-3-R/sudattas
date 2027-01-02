#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, "..");
const frontendDir = process.env.FRONTEND_BUILD_ROOT
  ? path.resolve(process.env.FRONTEND_BUILD_ROOT)
  : path.join(repoRoot, "frontend");
const nextDir = path.join(frontendDir, ".next");

function toKB(bytes) {
  return Number((bytes / 1024).toFixed(2));
}

function readJson(filePath) {
  return JSON.parse(fs.readFileSync(filePath, "utf8"));
}

function fileSizeBytes(filePath) {
  return fs.statSync(filePath).size;
}

function checkExists(filePath) {
  if (!fs.existsSync(filePath)) {
    throw new Error(`Missing required build artifact: ${filePath}`);
  }
}

const violations = [];
const checks = [];

function assertBudget(name, actualBytes, maxBytes, detailPath) {
  const ok = actualBytes <= maxBytes;
  checks.push({
    name,
    actualKB: toKB(actualBytes),
    maxKB: toKB(maxBytes),
    detailPath,
    ok,
  });
  if (!ok) {
    violations.push(
      `${name}: ${toKB(actualBytes)}KB exceeds budget ${toKB(maxBytes)}KB (${detailPath})`
    );
  }
}

try {
  checkExists(nextDir);

  const buildManifestPath = path.join(nextDir, "build-manifest.json");
  checkExists(buildManifestPath);
  const buildManifest = readJson(buildManifestPath);

  const rootAssets = [
    ...(buildManifest.polyfillFiles ?? []),
    ...(buildManifest.rootMainFiles ?? []),
  ];
  const uniqueRootAssets = [...new Set(rootAssets)];

  let rootTotalBytes = 0;
  for (const asset of uniqueRootAssets) {
    const fullAssetPath = path.join(nextDir, asset);
    checkExists(fullAssetPath);
    const size = fileSizeBytes(fullAssetPath);
    rootTotalBytes += size;
    assertBudget(
      `root asset ${asset}`,
      size,
      300 * 1024,
      path.relative(repoRoot, fullAssetPath)
    );
  }
  assertBudget(
    "first-load root JS total",
    rootTotalBytes,
    900 * 1024,
    "build-manifest rootMainFiles + polyfillFiles"
  );

  // Count unique emitted client assets, including shared root assets, as an upper bound.
  // A browser trace measures actual transferred bytes separately.
  const routeBudgets = [
    { rel: "server/app/page_client-reference-manifest.js", maxKB: 43 },
    { rel: "server/app/product/[id]/page_client-reference-manifest.js", maxKB: 45 },
    { rel: "server/app/collections/[slug]/page_client-reference-manifest.js", maxKB: 46 },
    { rel: "server/app/bag/page_client-reference-manifest.js", maxKB: 43 },
    { rel: "server/app/checkout/address/page_client-reference-manifest.js", maxKB: 40 },
    { rel: "server/app/profile/page_client-reference-manifest.js", maxKB: 43 },
    { rel: "server/app/imtheboss/page_client-reference-manifest.js", maxKB: 66 },
    { rel: "server/app/imtheboss/products/page_client-reference-manifest.js", maxKB: 47 },
    { rel: "server/app/imtheboss/orders/page_client-reference-manifest.js", maxKB: 46 },
    { rel: "server/app/imtheboss/customers/page_client-reference-manifest.js", maxKB: 47 },
  ];

  for (const budget of routeBudgets) {
    const full = path.join(nextDir, budget.rel);
    checkExists(full);
    const manifest = fs.readFileSync(full, "utf8");
    const routeAssets = [...manifest.matchAll(/"(?:\/_next\/)?(static\/chunks\/[^"]+\.(?:js|css))"/g)].map((match) => match[1]);
    if (!routeAssets.length) throw new Error(`No client assets found in ${budget.rel}`);
    const size = [...new Set([...uniqueRootAssets, ...routeAssets])]
      .reduce((bytes, asset) => bytes + fileSizeBytes(path.join(nextDir, asset)), 0);
    assertBudget(
      `route client assets ${budget.rel}`,
      size,
      1800 * 1024,
      path.relative(repoRoot, full)
    );
  }

  const chunksDir = path.join(nextDir, "static", "chunks");
  checkExists(chunksDir);
  const chunkFiles = fs
    .readdirSync(chunksDir)
    .filter((name) => name.endsWith(".js"))
    .map((name) => path.join(chunksDir, name));
  const largestChunk = chunkFiles
    .map((filePath) => ({ filePath, bytes: fileSizeBytes(filePath) }))
    .sort((a, b) => b.bytes - a.bytes)[0];

  if (largestChunk) {
    assertBudget(
      "largest static chunk",
      largestChunk.bytes,
      650 * 1024,
      path.relative(repoRoot, largestChunk.filePath)
    );
  }
  const videoDir = path.join(frontendDir, "public", "videos", "web");
  for (const name of fs.readdirSync(videoDir).filter((file) => file.endsWith(".mp4"))) {
    assertBudget(`video derivative ${name}`, fileSizeBytes(path.join(videoDir, name)), 4 * 1024 * 1024, videoDir);
  }

  for (const check of checks) {
    const status = check.ok ? "OK" : "FAIL";
    console.log(
      `[${status}] ${check.name}: ${check.actualKB}KB / ${check.maxKB}KB (${check.detailPath})`
    );
  }

  if (violations.length > 0) {
    console.error("\nPerformance budget violations:");
    for (const v of violations) {
      console.error(`- ${v}`);
    }
    process.exit(1);
  }

  console.log("\nFrontend performance budgets passed.");
} catch (error) {
  console.error(`Failed to verify frontend performance budgets: ${error.message}`);
  process.exit(1);
}
