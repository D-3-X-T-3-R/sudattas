import {
  IndianRupee, LayoutDashboard, Mail, MessageSquareText, Package, ScrollText, Settings, ShoppingCart, Tag, Users,
  type LucideIcon,
} from "lucide-react";

/**
 * Single source of truth for the admin panel's grouped nav sections. Each group collapses
 * to one sidebar entry (in admin-shell.tsx) whose page renders a tab bar (AdminGroupTabs)
 * for switching between the group's members — the pages themselves are unchanged, separate
 * routes; this only adds a shared tab affordance across them so they read as one section.
 */

export interface AdminGroupTab {
  href: string;
  label: string;
}

export const CATALOG_GROUP_TABS: AdminGroupTab[] = [
  { href: "/imtheboss/products", label: "Products" },
  { href: "/imtheboss/inventory", label: "Inventory" },
];

export const ORDERS_GROUP_TABS: AdminGroupTab[] = [
  { href: "/imtheboss/orders", label: "Orders" },
  { href: "/imtheboss/shipments", label: "Shipments" },
  // Returns tab temporarily hidden (2026-09-12) while testing the exchange flow in
  // isolation — the page/route itself is untouched, just unreachable via nav. Re-add this
  // line to bring it back.
  // { href: "/imtheboss/returns", label: "Returns" },
  { href: "/imtheboss/exchanges", label: "Exchanges" },
];

export const FINANCE_GROUP_TABS: AdminGroupTab[] = [
  { href: "/imtheboss/payments", label: "Payments" },
  { href: "/imtheboss/refunds", label: "Refunds" },
  { href: "/imtheboss/transactions", label: "Transactions" },
];

export const ADMIN_BASE = "/imtheboss";

interface AdminNavItem {
  href: string;
  icon: LucideIcon;
  label: string;
  /** Pages reached through this item's tab bar, which should also highlight it. */
  match?: string[];
}

const ORDERS: AdminNavItem = {
  href: `${ADMIN_BASE}/orders`,
  icon: ShoppingCart,
  label: "Orders",
  match: [`${ADMIN_BASE}/shipments`, `${ADMIN_BASE}/returns`, `${ADMIN_BASE}/exchanges`],
};
const PRODUCTS: AdminNavItem = {
  href: `${ADMIN_BASE}/products`,
  icon: Package,
  label: "Products",
  match: [`${ADMIN_BASE}/inventory`],
};
const PAYMENTS: AdminNavItem = {
  href: `${ADMIN_BASE}/payments`,
  icon: IndianRupee,
  label: "Payments",
  match: [`${ADMIN_BASE}/refunds`, `${ADMIN_BASE}/transactions`],
};

export const ADMIN_NAV: { label?: string; items: AdminNavItem[] }[] = [
  { items: [{ href: ADMIN_BASE, icon: LayoutDashboard, label: "Dashboard" }] },
  { label: "Shop", items: [ORDERS, PRODUCTS, PAYMENTS] },
  {
    label: "Customers",
    items: [
      { href: `${ADMIN_BASE}/customers`, icon: Users, label: "Customers" },
      { href: `${ADMIN_BASE}/reviews`, icon: MessageSquareText, label: "Reviews" },
      { href: `${ADMIN_BASE}/coupons`, icon: Tag, label: "Coupons" },
      { href: `${ADMIN_BASE}/newsletter`, icon: Mail, label: "Newsletter" },
    ],
  },
  {
    label: "Manage",
    items: [
      { href: `${ADMIN_BASE}/settings`, icon: Settings, label: "Settings" },
      { href: `${ADMIN_BASE}/activity-log`, icon: ScrollText, label: "Activity log" },
    ],
  },
];

/** Phone and tablet shortcuts. Everything else sits behind "More". */
export const ADMIN_DOCK: AdminNavItem[] = [
  { href: ADMIN_BASE, icon: LayoutDashboard, label: "Home" },
  ORDERS,
  PRODUCTS,
  PAYMENTS,
];

export function activeAdminHref(pathname: string): string | undefined {
  const isUnder = (href: string) => pathname === href || pathname.startsWith(`${href}/`);
  return ADMIN_NAV.flatMap(({ items }) => items).find(({ href, match = [] }) =>
    href === ADMIN_BASE ? pathname.replace(/\/$/, "") === ADMIN_BASE : [href, ...match].some(isUnder)
  )?.href;
}

export function adminPageTitle(pathname: string, orderId?: string): string {
  const segment = pathname.replace(new RegExp(`^${ADMIN_BASE}/?`), "").replace(/\/$/, "");
  if (!segment) return "Dashboard";
  if (segment === "orders/new") return "Create order";
  if (segment.startsWith("orders/")) return orderId ? `Order #${orderId}` : "Order details";
  const known = [
    ...ADMIN_NAV.flatMap(({ items }) => items),
    ...CATALOG_GROUP_TABS, ...ORDERS_GROUP_TABS, ...FINANCE_GROUP_TABS,
    { href: `${ADMIN_BASE}/returns`, label: "Returns" },
  ];
  return known.find(({ href }) => href === `${ADMIN_BASE}/${segment}`)?.label ?? "Admin";
}
