"use client";

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { formatInrFromPaise } from "@/lib/money";
import { Skeleton } from "@/components/ui/skeleton";

const motionPreference = "(prefers-reduced-motion: reduce)";
const duration = 1000;

function subscribeToMotionPreference(onChange: () => void) {
  const media = window.matchMedia?.(motionPreference);
  media?.addEventListener?.("change", onChange);
  return () => media?.removeEventListener?.("change", onChange);
}

function prefersReducedMotion() {
  return window.matchMedia?.(motionPreference).matches ?? false;
}

const formatInteger = (value: number) => String(Math.round(value));

function useAnimatedAdminValue(target: number, animateFromZero: boolean, pending: boolean) {
  const reducedMotion = useSyncExternalStore(subscribeToMotionPreference, prefersReducedMotion, () => false);
  const current = useRef(animateFromZero ? 0 : target);
  const [displayed, setDisplayed] = useState(animateFromZero ? 0 : target);

  useEffect(() => {
    if (pending) return;
    const from = current.current;
    const animated = !reducedMotion && Number.isFinite(from) && Number.isFinite(target);
    if (Object.is(from, target)) return;
    const start = performance.now();
    let frame = requestAnimationFrame(function tick(now) {
      const progress = animated ? Math.min(1, Math.max(0, (now - start) / duration)) : 1;
      const next = progress === 1 ? target : from + (target - from) * (1 - (1 - progress) ** 2);
      current.current = next;
      setDisplayed(next);
      if (progress < 1) frame = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(frame);
  }, [target, reducedMotion, pending]);

  if (pending) return displayed;
  return reducedMotion || !Number.isFinite(displayed) || !Number.isFinite(target) ? target : displayed;
}

function RollingDigits({
  value,
  format,
  digitScale,
}: {
  value: number;
  format: (value: number) => string;
  digitScale: number;
}) {
  const magnitude = Math.abs(value) * digitScale;
  if (!Number.isSafeInteger(Math.ceil(magnitude))) return format(value);

  const direction = value < 0 ? -1 : 1;
  const layout = format(direction * Math.ceil(magnitude) / digitScale);
  const currentDigitCount = format(direction * Math.floor(magnitude) / digitScale).match(/\d/g)?.length ?? 0;
  let place = (layout.match(/\d/g)?.length ?? 0) - 1;

  return Array.from(layout, (character, index) => {
    if (!/\d/.test(character)) return <span key={`symbol-${index}`}>{character}</span>;

    const power = 10 ** place;
    const digitPlace = place--;
    const whole = Math.floor(magnitude / power);
    // Each higher digit rolls during the final step of the digit to its right.
    const fraction = Math.max(0, magnitude % power - (power - 1));
    const offset = direction * fraction * 100;
    const leadingZero = digitPlace >= currentDigitCount;

    return (
      <span key={digitPlace} className="relative inline-grid overflow-hidden">
        <span className="invisible">0</span>
        <span className="absolute inset-0" style={{ transform: `translateY(${-offset}%)` }}>
          {leadingZero ? "" : whole % 10}
        </span>
        <span className="absolute inset-0" style={{ transform: `translateY(${direction * 100 - offset}%)` }}>
          {(whole + 1) % 10}
        </span>
      </span>
    );
  });
}

export function AdminNumber({
  value,
  format = formatInteger,
  finalText,
  animateFromZero = false,
  pending = false,
  digitScale = 1,
}: {
  value: number | string | null | undefined;
  format?: (value: number) => string;
  finalText?: string;
  animateFromZero?: boolean;
  pending?: boolean;
  digitScale?: number;
}) {
  const target = value == null || String(value).trim() === "" ? NaN : Number(value);
  const displayed = useAnimatedAdminValue(target, animateFromZero, pending);
  const settled = pending ? displayed : target;
  const final = finalText ?? (Number.isFinite(settled) ? format(settled) : "N/A");
  const rolling = !Object.is(displayed, settled) && Number.isFinite(displayed);

  if (pending) return <span role="status" aria-label="Loading value"><Skeleton className="inline-block h-[1em] w-[3ch] align-middle" /></span>;

  return (
    <span className="relative tabular-nums">
      {rolling ? (
        <>
          <span aria-hidden="true"><RollingDigits value={displayed} format={format} digitScale={digitScale} /></span>
          <span className="sr-only">{final}</span>
        </>
      ) : final}
    </span>
  );
}

export function AdminAmount({
  paise,
  formatted,
  animateFromZero,
}: {
  paise?: string | number | null;
  formatted?: string;
  animateFromZero?: boolean;
}) {
  // Some older responses carry a formatted amount without a raw paise field.
  const rupees = formatted?.replace(/INR|Rs\.?|[₹,\s]/gi, "");
  const value = paise != null && String(paise).trim() !== ""
    ? paise
    : rupees && /^-?\d+(\.\d+)?$/.test(rupees) ? Math.round(Number(rupees) * 100) : null;
  return <AdminNumber value={value} format={formatInrFromPaise} finalText={value == null ? formatted : undefined} animateFromZero={animateFromZero} />;
}
