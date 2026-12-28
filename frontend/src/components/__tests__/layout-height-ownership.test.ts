import { readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";

const sourceRoot = join(process.cwd(), "src");
const viewportOwners = new Set([
  "app/layout.tsx",
  "app/globals.css",
  "app/storefront-coming-soon/storefront-coming-soon.module.css",
  "app/imtheboss/login/page.tsx",
  "components/admin-shell.tsx",
  "components/app-error-boundary.tsx",
]);

function sourceFiles(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
    const file = join(directory, entry.name);
    if (entry.isDirectory()) return entry.name === "__tests__" ? [] : sourceFiles(file);
    return /\.(?:tsx?|css)$/.test(entry.name) && !/\.test\./.test(entry.name) ? [file] : [];
  });
}

it("keeps full-viewport minimum heights in the app and standalone shells", () => {
  const duplicates = sourceFiles(sourceRoot).flatMap(file => {
    const name = relative(sourceRoot, file).replaceAll("\\", "/");
    if (viewportOwners.has(name)) return [];
    const source = readFileSync(file, "utf8");
    return /\bmin-h-(?:screen|dvh|svh)\b|\bmin-h-\[100(?:d|s)?vh\]|minHeight\s*:\s*["']100(?:d|s)?vh|min-height:\s*100(?:d|s)?vh\b/.test(source)
      ? [name]
      : [];
  });

  // Route content sits below the header and must not reserve another entire screen.
  expect(duplicates).toEqual([]);
});
