export function isPublicCatalogName(name: string): boolean {
  const normalized = name.trim().toLowerCase();
  return normalized !== "" && !/^(itest|test|e2e|mock|seed)[_-]/.test(normalized);
}
