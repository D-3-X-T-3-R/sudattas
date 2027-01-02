import { cn } from "@/lib/utils";

type AddressBlockProps = {
  address: {
    recipientName?: string | null;
    phoneNumber?: string | null;
    country?: string | null;
    stateRegion: string;
    city: string;
    postalCode: string;
    road?: string | null;
    apartmentNoOrName?: string | null;
  };
  className?: string;
};

export const joinAddress = (parts: (string | null | undefined)[]) => parts.filter((part) => part?.trim()).join(", ");

/** A saved address. The bag and the profile show it the same way. */
export function AddressBlock({ address, className }: AddressBlockProps) {
  const street = joinAddress([address.apartmentNoOrName, address.road]);
  // Most orders stay in India, so only other countries are worth a mention.
  const abroad = address.country?.trim().toLowerCase() === "india" ? null : address.country;
  const region = joinAddress([address.city, address.stateRegion, address.postalCode, abroad]);
  return (
    <div className={cn("break-words text-sm leading-relaxed", className)}>
      {address.recipientName?.trim() ? <p className="font-semibold text-[var(--color-ink)]">{address.recipientName}</p> : null}
      {street ? <p className="text-[var(--color-ink)]">{street}</p> : null}
      {region ? <p className="text-[var(--color-muted)]">{region}</p> : null}
      {address.phoneNumber ? <p className="text-[var(--color-muted)]">{address.phoneNumber}</p> : null}
    </div>
  );
}
