import { Headset, MapPin, Package, User, type LucideIcon } from "lucide-react";
import { SlidingTabIndicator } from "@/components/ui/sliding-tab-indicator";
import { cn } from "@/lib/utils";

export type ProfileNavId = "profile" | "orders" | "addresses" | "support";

const NAV_ITEMS: { id: ProfileNavId; label: string; Icon: LucideIcon }[] = [
  { id: "profile", label: "Profile", Icon: User },
  { id: "orders", label: "Orders", Icon: Package },
  { id: "addresses", label: "Addresses", Icon: MapPin },
  { id: "support", label: "Support", Icon: Headset },
];

/** Same soft green pill as the mobile bottom bar: a rounded track on phones, a sidebar list on desktop. */
export function ProfileNav({ active, onSelect }: { active: ProfileNavId; onSelect: (id: ProfileNavId) => void }) {
  return (
    <nav
      className="profile-tabs relative mt-3 flex rounded-full border border-[var(--color-line)] bg-[var(--color-surface)] p-1 shadow-[var(--shadow-soft)] lg:mt-6 lg:flex-col lg:gap-2 lg:rounded-none lg:border-0 lg:bg-transparent lg:p-0 lg:shadow-none"
      aria-label="Account sections"
    >
      <SlidingTabIndicator
        activeId={active}
        className="rounded-full bg-[var(--color-green)]/10"
      />
      {NAV_ITEMS.map(({ id, label, Icon }) => (
        <button
          key={id}
          type="button"
          data-tab-id={id}
          aria-current={active === id ? "page" : undefined}
          onClick={() => onSelect(id)}
          className={cn(
            "relative inline-flex min-h-11 flex-auto items-center justify-center rounded-full px-1 text-sm font-medium transition-colors hover:text-[var(--color-green)] lg:justify-start lg:gap-3 lg:px-4",
            active === id ? "text-[var(--color-green)]" : "text-[var(--color-muted)] lg:hover:bg-[var(--color-green)]/5"
          )}
        >
          <Icon className="hidden h-5 w-5 shrink-0 lg:block" strokeWidth={1.8} aria-hidden="true" />
          {label}
        </button>
      ))}
    </nav>
  );
}
