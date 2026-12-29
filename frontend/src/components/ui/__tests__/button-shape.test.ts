import { readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";

const sourceRoot = join(process.cwd(), "src");

function sourceFiles(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
    const file = join(directory, entry.name);
    if (entry.isDirectory()) return entry.name === "__tests__" ? [] : sourceFiles(file);
    return entry.name.endsWith(".tsx") && !entry.name.includes(".test.") ? [file] : [];
  });
}

/** Returns the opening tag, ignoring ">" inside JSX expressions. */
function openingTag(source: string, start: number): string {
  let depth = 0;
  for (let i = start; i < source.length; i++) {
    if (source[i] === "{") depth++;
    else if (source[i] === "}") depth--;
    else if (source[i] === ">" && depth === 0) return source.slice(start, i + 1);
  }
  return source.slice(start);
}

it("keeps shared button corners and heights controlled by tokens", () => {
  const overrides = sourceFiles(sourceRoot).flatMap(file => {
    const source = readFileSync(file, "utf8");
    return [...source.matchAll(/<Button\b/g)]
      .map(match => openingTag(source, match.index))
      .filter(tag => /[\s"'`:](?:rounded(?:-|\b)|(?:min-|max-)?h-(?:\d|\[|auto))|borderRadius/.test(tag))
      .map(tag => `${relative(sourceRoot, file)}: ${tag.replace(/\s+/g, " ").slice(0, 120)}`);
  });

  expect(overrides).toEqual([]);
});
