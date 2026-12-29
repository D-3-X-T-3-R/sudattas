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

const files = sourceFiles(sourceRoot).map(file => ({
  name: relative(sourceRoot, file).replaceAll("\\", "/"),
  source: readFileSync(file, "utf8"),
}));

it("keeps text at 12px or larger", () => {
  expect(files.filter(file => /text-\[(?:[1-9]|1[01])(?:\.\d+)?px\]/.test(file.source)).map(file => file.name)).toEqual([]);
});

it("uses the shared select and textarea", () => {
  const raw = files.filter(file => !file.name.startsWith("components/ui/") && /<(?:select|textarea)\b/.test(file.source));
  expect(raw.map(file => file.name)).toEqual([]);
});

it("uses color tokens instead of hex classes", () => {
  expect(files.filter(file => /-\[#[0-9a-f]{3,8}\]/i.test(file.source)).map(file => file.name)).toEqual([]);
});
