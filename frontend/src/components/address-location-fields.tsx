"use client";

import { useEffect, useRef, useState } from "react";
import { Country, State, City } from "country-state-city";

type Location = { postalCode: string; stateRegion: string; city: string; country: string };

export function AddressLocationFields<T extends Location>({ value, onChange, idPrefix }: {
  value: T; onChange: (updater: (previous: T) => T) => void; idPrefix: string;
}) {
  const [result, setResult] = useState<{ key: string; message: string; cities: string[]; error?: boolean; invalidPin?: boolean } | null>(null);
  const [savedPincode, setSavedPincode] = useState(value.city && value.stateRegion ? value.postalCode : null);
  const postalInput = useRef<HTMLInputElement>(null);
  const country = Country.getAllCountries().find(c => c.name === value.country || c.isoCode === value.country);
  const countryIso = country?.isoCode ?? "IN";
  const lookupKey = `${countryIso}:${value.postalCode}`;
  const shouldLookup = countryIso === "IN" && /^[1-9]\d{5}$/.test(value.postalCode) && value.postalCode !== savedPincode;
  const lookup = result?.key === lookupKey ? result.message : shouldLookup ? "Looking up pincode..." : "";
  const postalCities = result?.key === lookupKey ? result.cities : [];
  const states = State.getStatesOfCountry(countryIso);
  const state = states.find(s => s.name === value.stateRegion || s.isoCode === value.stateRegion);
  const cities = [...new Set([
    ...City.getCitiesOfState(countryIso, state?.isoCode ?? "").map(c => c.name),
    ...postalCities,
    ...(value.city ? [value.city] : []),
  ])].sort();

  useEffect(() => {
    if (!shouldLookup) return;
    const controller = new AbortController();
    fetch(`/api/locations/pincode/${value.postalCode}`, { signal: controller.signal })
      .then(async response => {
        if (!response.ok) throw new Error(response.status === 404 ? "Pincode not found. Check the six-digit pincode." : "Pincode lookup unavailable. Please select your state and city.");
        return response.json() as Promise<{ state: string; city: string; cities: string[] }>;
      })
      .then(result => {
        if (controller.signal.aborted) return;
        onChange(previous => ({ ...previous, stateRegion: result.state, city: result.city, country: "India" }));
        setResult({ key: lookupKey, cities: result.cities, message: "City and state filled from pincode. You can change them below." });
      })
      .catch((error: Error) => {
        if (!controller.signal.aborted) setResult({ key: lookupKey, cities: [], error: true, invalidPin: error.message.startsWith("Pincode not found"), message: error.message.startsWith("Pincode") ? error.message : "Pincode lookup unavailable. Please select your state and city." });
      });
    return () => controller.abort();
  }, [value.postalCode, countryIso, onChange, lookupKey, shouldLookup]);

  useEffect(() => {
    postalInput.current?.setCustomValidity(result?.key === lookupKey && result.invalidPin ? result.message : "");
  }, [result, lookupKey]);

  const fieldClass = "h-11 w-full rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] px-3 text-sm";
  return <>
    <div>
      <label htmlFor={`${idPrefix}-postal-code`} className="mb-1 block text-xs text-[var(--color-muted)]">Pincode</label>
      <input ref={postalInput} id={`${idPrefix}-postal-code`} required pattern="[1-9][0-9]{5}" maxLength={6} inputMode="numeric" autoComplete="postal-code" value={value.postalCode} onChange={e => { setSavedPincode(null); onChange(p => ({ ...p, postalCode: e.target.value.replace(/\D/g, "").slice(0, 6) })); }} className={fieldClass} aria-invalid={Boolean(result?.key === lookupKey && result.invalidPin)} aria-describedby={`${idPrefix}-lookup`} />
      <p id={`${idPrefix}-lookup`} data-error={result?.key === lookupKey && result.error} role={result?.key === lookupKey && result.error ? "alert" : "status"} className="mt-1 text-xs text-[var(--color-muted)]">{lookup}</p>
    </div>
    <div>
      <label htmlFor={`${idPrefix}-state`} className="mb-1 block text-xs text-[var(--color-muted)]">State / region</label>
      <select id={`${idPrefix}-state`} required value={state?.name ?? value.stateRegion} onChange={e => { setResult(previous => previous ? { ...previous, cities: [] } : previous); onChange(p => ({ ...p, stateRegion: e.target.value, city: "" })); }} className={fieldClass} autoComplete="address-level1">
        <option value="">Select state / region</option>
        {value.stateRegion && !state && <option>{value.stateRegion}</option>}
        {states.map(s => <option key={s.isoCode}>{s.name}</option>)}
      </select>
    </div>
    <div>
      <label htmlFor={`${idPrefix}-city`} className="mb-1 block text-xs text-[var(--color-muted)]">City</label>
      <select id={`${idPrefix}-city`} required value={value.city} disabled={!value.stateRegion} onChange={e => onChange(p => ({ ...p, city: e.target.value }))} className={fieldClass} autoComplete="address-level2">
        <option value="">Select city</option>
        {cities.map(city => <option key={city}>{city}</option>)}
      </select>
    </div>
    <div>
      <label htmlFor={`${idPrefix}-country`} className="mb-1 block text-xs text-[var(--color-muted)]">Country</label>
      <select id={`${idPrefix}-country`} required value={country?.name ?? value.country} onChange={e => onChange(p => ({ ...p, country: e.target.value, stateRegion: "", city: "" }))} className={fieldClass} autoComplete="country-name">
        {Country.getAllCountries().map(c => <option key={c.isoCode}>{c.name}</option>)}
      </select>
    </div>
  </>;
}
