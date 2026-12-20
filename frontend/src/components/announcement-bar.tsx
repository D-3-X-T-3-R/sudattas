"use client";
import { useStorefrontSettings } from "@/context/storefront-settings-context";
import { INR } from "@/lib/constants";

export function AnnouncementBar() {
  const settings = useStorefrontSettings();
  if (!settings) return null;
  return (
    <div
      className="relative border-b border-[var(--color-line)] text-[11px] text-[var(--color-muted)]"
    >
      <div className="mx-auto flex max-w-[2000px] items-center justify-between px-4 py-2.5 pl-6 sm:pl-4">
        <span className="flex items-center gap-2">
          <span className="absolute left-0 top-0 bottom-0 w-1 bg-[var(--color-accent-gold)]" />
          {settings.freeShippingThresholdMinor === 0 ? "Complimentary shipping" : <>Complimentary shipping above <span className="font-sans">{INR.format(settings.freeShippingThresholdMinor / 100)}</span></>} • {settings.returnWindowDays}-day returns
        </span>
        <span className="hidden sm:block">
          Support: WhatsApp-style chat (replace)
        </span>
      </div>
    </div>
  );
}
