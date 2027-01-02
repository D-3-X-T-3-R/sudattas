export function normalizeCatalogLabel(value: string | null | undefined): string {
  const [first, ...rest] = Array.from((value ?? "").trim().toLocaleLowerCase());
  return first ? first.toLocaleUpperCase() + rest.join("") : "";
}

export function isSareeCategory(name: string | undefined): boolean {
  return /^(saree|sarees)$/i.test(name?.trim() ?? "");
}
