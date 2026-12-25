import { RowsSkeleton } from "@/components/ui/skeleton";

export default function AdminSectionLoading() {
  return <div className="mx-auto w-full max-w-[1280px]">
    <RowsSkeleton label="Loading section" />
  </div>;
}
