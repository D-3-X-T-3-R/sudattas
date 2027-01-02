"use client";
import { createContext, useContext, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { storefrontSettingsSchema, type StorefrontSettings } from "@/lib/business-settings";

const Context = createContext<StorefrontSettings | null>(null);

export function StorefrontSettingsProvider({ children, enabled }: { children: ReactNode; enabled: boolean }) {
  const query = useQuery({
    queryKey: ["storefront", "settings"], enabled,
    queryFn: async () => {
      const response = await fetch("/api/storefront-settings", { cache: "no-store" });
      if (!response.ok) throw new Error("Could not load store settings.");
      return storefrontSettingsSchema.parse(await response.json());
    },
    staleTime: 30000, refetchInterval: 30000, retry: false,
  });
  return <Context.Provider value={query.data ?? null}>{children}</Context.Provider>;
}

export function useStorefrontSettings() { return useContext(Context); }
