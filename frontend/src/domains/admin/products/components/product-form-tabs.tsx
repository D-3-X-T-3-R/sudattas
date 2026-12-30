import { Check } from "lucide-react";
import { AdminTabButton, AdminTabStrip } from "@/components/admin/admin-tab-strip";
import { PRODUCT_FORM_SECTIONS } from "@/domains/admin/products/product-form-progress";
import { cn } from "@/lib/utils";

type SectionId = (typeof PRODUCT_FORM_SECTIONS)[number]["id"];

function StepBadge({ state }: { state: "todo" | "complete" | "error" }) {
  return (
    <span
      aria-hidden="true"
      data-step-state={state}
      className={cn(
        "flex h-[1.125rem] w-[1.125rem] shrink-0 items-center justify-center rounded-full border-[1.5px] text-xs font-bold leading-none text-white",
        state === "todo" && "border-[var(--color-line-strong)]",
        state === "complete" && "border-[var(--color-green)] bg-[var(--color-green)]",
        state === "error" && "border-[var(--color-error)] bg-[var(--color-error)]"
      )}
    >
      {state === "complete" ? <Check className="h-3 w-3" strokeWidth={3.5} /> : state === "error" ? "!" : null}
    </span>
  );
}

/**
 * All five tabs always fit. When the form is narrow they become equal columns, and the
 * badge sits under the word. Every tab always has a badge (empty ring, tick or "!"), so
 * finishing a section never moves the row.
 */
export function ProductFormTabs({ active, isComplete, hasError, onSelect }: {
  active: SectionId;
  isComplete: (id: SectionId) => boolean;
  hasError: (id: SectionId) => boolean;
  onSelect: (id: SectionId) => void;
}) {
  return (
    <div className="@container">
      <AdminTabStrip activeId={active} role="tablist" aria-label="Product form sections" className="@max-xl:grid @max-xl:rounded-[2rem] @max-xl:w-full @max-xl:grid-cols-5">
        {PRODUCT_FORM_SECTIONS.map(({ id, label }) => {
          const error = hasError(id);
          const complete = isComplete(id) && !error;
          return (
            <AdminTabButton
              key={id}
              role="tab"
              aria-label={`${label}${error ? " needs attention" : complete ? " complete" : ""}`}
              active={active === id}
              tabId={id}
              onClick={() => onSelect(id)}
              className={cn("gap-1.5 @max-xl:min-h-14 @max-xl:min-w-0 @max-xl:flex-col @max-xl:gap-1 @max-xl:px-0 @max-xl:text-xs", error && "font-semibold text-[var(--color-error)] hover:text-[var(--color-error)]")}
            >
              {id === "stock" ? (
                <span className="inline-block @max-xl:first-letter:uppercase"><span className="@max-xl:hidden">Size &amp; </span>stock</span>
              ) : label}
              <StepBadge state={error ? "error" : complete ? "complete" : "todo"} />
            </AdminTabButton>
          );
        })}
      </AdminTabStrip>
    </div>
  );
}
