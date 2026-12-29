type BagSelectionHeaderProps = {
  allSelected: boolean;
  selectedCount: number;
  totalCount: number;
  onToggleAll: () => void;
};

export function BagSelectionHeader({ allSelected, selectedCount, totalCount, onToggleAll }: BagSelectionHeaderProps) {
  return (
    <div className="flex items-center justify-between gap-3 border-b border-[var(--color-line)] px-4 py-1 text-sm lg:px-6 lg:py-2">
      <p className="text-[var(--color-muted)]">{selectedCount} of {totalCount} selected</p>
      <button
        type="button"
        onClick={onToggleAll}
        className="inline-flex min-h-11 items-center font-semibold text-[var(--color-green)] hover:text-[var(--color-green-2)]"
      >
        {allSelected ? "Deselect all" : "Select all"}
      </button>
    </div>
  );
}
