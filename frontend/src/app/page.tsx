import { Storefront } from "@/components/storefront";
import { CatalogDirectory } from "@/components/catalog-directory";

export default function Home() {
  return <main><Storefront discovery={<CatalogDirectory />} /></main>;
}
