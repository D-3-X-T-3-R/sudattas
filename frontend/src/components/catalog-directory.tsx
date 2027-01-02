import Link from "next/link";
import { Accordion } from "@/components/ui/accordion";
import { getPublicCatalog } from "@/lib/public-catalog-server";
import { isPublicCatalogName, slugifyCategoryName } from "@/lib/storefront-collection-page";
import { productPath } from "@/lib/product-url";
import { cn } from "@/lib/utils";

function ProductLinks({ products, className }: {
  products: NonNullable<Awaited<ReturnType<typeof getPublicCatalog>>>["products"];
  className?: string;
}) {
  return <ul className={cn("grid gap-3 text-sm underline underline-offset-4 lg:grid-cols-3", className)}>
    {products.map(product =>
      <li key={product.productId}><Link className="inline-flex min-h-11 items-center" href={productPath({ id: product.productId, slug: product.slug })}>{product.name}</Link></li>)}
  </ul>;
}

/** Visible server-rendered links keep catalog discovery independent of client effects. */
export async function CatalogDirectory({ allProducts = false }: { allProducts?: boolean }) {
  const catalog = await getPublicCatalog().catch(() => null);
  if (!catalog) return null;
  return <section className="mx-auto max-w-[var(--container-max)] px-[var(--gutter-mobile)] py-10 lg:px-[var(--gutter-tablet)]">
    <h2 className="font-display text-2xl text-[var(--color-green)]">Browse our collections</h2>
    <ul className="mt-4 flex flex-wrap gap-x-6 gap-y-3 text-sm underline underline-offset-4">
      {catalog.categories.filter(category => isPublicCatalogName(category.name)).map(category =>
        <li key={category.categoryId}><Link className="inline-flex min-h-11 items-center" href={`/collections/${slugifyCategoryName(category.name)}`}>{category.name}</Link></li>)}
    </ul>
    {allProducts ? (
      // Folded, but still in the page for search engines.
      <div className="mt-6 max-w-4xl border-t border-[var(--color-line)]">
        <Accordion title={`All available pieces (${catalog.products.length})`}><ProductLinks products={catalog.products} /></Accordion>
      </div>
    ) : <>
      <h2 className="mt-8 font-display text-2xl text-[var(--color-green)]">Discover our pieces</h2>
      <ProductLinks products={catalog.products.slice(0, 8)} className="mt-4" />
    </>}
    <p className="mt-6 text-sm leading-7">Explore <Link href="/collections" className="underline">all collections</Link>{/* , read <Link href="/journal" className="underline">our journal</Link> */}, or learn <Link href="/about" className="underline">about Sudatta&apos;s</Link>. For help choosing a piece, see our <Link href="/size-fit-guide" className="underline">size guide</Link> and <Link href="/contact" className="underline">contact support</Link>.</p>
  </section>;
}
