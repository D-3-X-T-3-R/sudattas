import { CheckIcon } from "@/domains/bag/components/bag-shared";
import { Button } from "@/components/ui/button";

type BagSelectionHeaderProps = {
  allSelected: boolean;
  selectedCount: number;
  totalCount: number;
  onToggleAll: () => void;
};

export function BagSelectionHeader({
  allSelected,
  selectedCount,
  totalCount,
  onToggleAll,
}: BagSelectionHeaderProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-3 shadow-none lg:shadow-[var(--shadow-subtle)]">
      <div>
        <p className="text-xs font-semibold uppercase tracking-[0.2em] text-[var(--color-muted)]">
          Selected Pieces
        </p>
        <p className="mt-1 text-sm text-[var(--color-ink)]">
          {selectedCount} of {totalCount} selected
        </p>
      </div>
      <Button
        type="button"
        onClick={onToggleAll}
        variant={allSelected ? "default" : "outline"} size="sm"
      >
        <span className="inline-flex h-4 w-4 items-center justify-center rounded-sm border border-current">
          <CheckIcon className="h-3 w-3" />
        </span>
        {allSelected ? "Deselect All" : "Select All"}
      </Button>
    </div>
  );
}
