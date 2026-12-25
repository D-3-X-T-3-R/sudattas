"use client";

import { useEffect, useRef, useState, type TouchEvent } from "react";
import Image from "next/image";
import * as Dialog from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import { bypassProductImageOptimization } from "@/lib/product-image-policy";

type Point = { x: number; y: number };
type Transform = Point & { scale: number };
const initial: Transform = { scale: 1, x: 0, y: 0 };
const clamp = (value: number, limit: number) => Math.max(-limit, Math.min(value, limit));

function ZoomPhoto({ images, index, name, onSelect }: {
  images: string[]; index: number; name: string; onSelect: (index: number) => void;
}) {
  const viewport = useRef<HTMLDivElement>(null);
  const photo = useRef<HTMLImageElement>(null);
  const [transform, setTransform] = useState(initial);
  const current = useRef(initial);
  const [slide, setSlide] = useState({ x: 0, animated: false });
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const drag = useRef<{ start: Point; transform: Transform; swipe: boolean } | null>(null);
  const pinch = useRef<{ distance: number; middle: Point; transform: Transform } | null>(null);
  const pinched = useRef(false);
  const mouse = useRef<Point | null>(null);

  useEffect(() => () => { if (timer.current) clearTimeout(timer.current); }, []);

  function update(next: Transform) {
    const rect = viewport.current?.getBoundingClientRect();
    const image = photo.current;
    const scale = Math.max(1, Math.min(4, next.scale));
    let width = rect?.width ?? 0;
    let height = rect?.height ?? 0;
    if (image?.naturalWidth && image.naturalHeight && rect) {
      const fit = Math.min(rect.width / image.naturalWidth, rect.height / image.naturalHeight);
      width = image.naturalWidth * fit;
      height = image.naturalHeight * fit;
    }
    const value = {
      scale,
      x: clamp(next.x, Math.max(0, (width * scale - (rect?.width ?? width)) / 2)),
      y: clamp(next.y, Math.max(0, (height * scale - (rect?.height ?? height)) / 2)),
    };
    current.current = value;
    setTransform(value);
  }

  function start(event: TouchEvent<HTMLDivElement>) {
    if (timer.current) return;
    const [a, b] = Array.from(event.touches);
    if (!a) return;
    if (b) {
      pinched.current = true;
      drag.current = null;
      setSlide({ x: 0, animated: false });
      pinch.current = {
        distance: Math.max(1, Math.hypot(b.clientX - a.clientX, b.clientY - a.clientY)),
        middle: { x: (a.clientX + b.clientX) / 2, y: (a.clientY + b.clientY) / 2 },
        transform: current.current,
      };
    } else {
      pinch.current = null;
      drag.current = { start: { x: a.clientX, y: a.clientY }, transform: current.current,
        swipe: current.current.scale === 1 && !pinched.current };
    }
  }

  function move(event: TouchEvent<HTMLDivElement>) {
    if (timer.current) return;
    const [a, b] = Array.from(event.touches);
    if (!a) return;
    const origin = pinch.current;
    if (b && origin) {
      const rect = event.currentTarget.getBoundingClientRect();
      const scale = Math.max(1, Math.min(4, origin.transform.scale * Math.hypot(b.clientX - a.clientX, b.clientY - a.clientY) / origin.distance));
      const ratio = scale / origin.transform.scale;
      update({ scale,
        x: (a.clientX + b.clientX) / 2 - rect.left - rect.width / 2 - ratio * (origin.middle.x - rect.left - rect.width / 2 - origin.transform.x),
        y: (a.clientY + b.clientY) / 2 - rect.top - rect.height / 2 - ratio * (origin.middle.y - rect.top - rect.height / 2 - origin.transform.y),
      });
    } else if (!b && drag.current) {
      const origin = drag.current;
      const dx = a.clientX - origin.start.x;
      const dy = a.clientY - origin.start.y;
      if (origin.swipe) {
        if (images.length > 1 && Math.abs(dx) > Math.abs(dy) * 1.25) setSlide({ x: dx, animated: false });
      } else update({ ...origin.transform, x: origin.transform.x + dx, y: origin.transform.y + dy });
    }
  }

  function end(event: TouchEvent<HTMLDivElement>) {
    if (timer.current) return;
    if (event.touches.length) { start(event); return; }
    const origin = drag.current;
    const touch = event.changedTouches[0];
    const dx = touch && origin ? touch.clientX - origin.start.x : 0;
    const dy = touch && origin ? touch.clientY - origin.start.y : 0;
    if (origin?.swipe && !pinched.current && images.length > 1 && Math.abs(dx) >= 40 && Math.abs(dx) > Math.abs(dy) * 1.25) {
      const direction = dx < 0 ? 1 : -1;
      setSlide({ x: -direction * (viewport.current?.clientWidth || window.innerWidth), animated: true });
      timer.current = setTimeout(() => onSelect((index + direction + images.length) % images.length),
        window.matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 220);
    } else setSlide({ x: 0, animated: true });
    drag.current = null;
    pinch.current = null;
    pinched.current = false;
  }

  const slides = images.length > 1 ? [(index - 1 + images.length) % images.length, index, (index + 1) % images.length] : [index];
  return (
    <div ref={viewport} role="group" aria-label="Zoomable product photo" data-no-back-swipe data-no-elastic-scroll
      className="relative min-h-0 flex-1 touch-none overflow-hidden select-none"
      onTouchStart={start} onTouchMove={move} onTouchEnd={end}
      onTouchCancel={() => { drag.current = null; pinch.current = null; pinched.current = false; setSlide({ x: 0, animated: false }); }}
      onDoubleClick={() => update(current.current.scale > 1 ? initial : { ...initial, scale: 2 })}
      onPointerDown={(event) => {
        if (event.pointerType !== "mouse" || event.button !== 0 || current.current.scale === 1) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        mouse.current = { x: event.clientX - current.current.x, y: event.clientY - current.current.y };
      }}
      onPointerMove={(event) => { if (event.pointerType === "mouse" && mouse.current) update({ ...current.current, x: event.clientX - mouse.current.x, y: event.clientY - mouse.current.y }); }}
      onPointerUp={() => { mouse.current = null; }} onLostPointerCapture={() => { mouse.current = null; }}>
      <div className="absolute inset-0 flex" style={{
        transform: `translate3d(calc(${images.length > 1 ? "-100%" : "0%"} + ${slide.x}px), 0, 0)`,
        transition: slide.animated ? "transform 220ms ease-out" : "none",
      }}>
        {slides.map((imageIndex, slot) => {
          const active = images.length === 1 || slot === 1;
          return <div key={slot} aria-hidden={!active} className="relative h-full w-full shrink-0">
            <Image ref={active ? photo : undefined} src={images[imageIndex]} alt={`${name}, photo ${imageIndex + 1}`} fill
              draggable={false} sizes="100vw" unoptimized={bypassProductImageOptimization(images[imageIndex])}
              className="object-contain" style={active ? { transform: `translate(${transform.x}px, ${transform.y}px) scale(${transform.scale})`, cursor: transform.scale > 1 ? "grab" : "zoom-in" } : undefined} />
          </div>;
        })}
      </div>
    </div>
  );
}

export function ProductPhotoViewer({ images, selectedIndex, onSelect, name, open, onOpenChange }: {
  images: string[]; selectedIndex: number; onSelect: (index: number) => void; name: string;
  open: boolean; onOpenChange: (open: boolean) => void;
}) {
  const index = Math.max(0, Math.min(selectedIndex, images.length - 1));
  const returnFocus = useRef<HTMLElement | null>(null);
  return <Dialog.Root open={open} onOpenChange={onOpenChange}>
    <Dialog.Portal>
      <Dialog.Overlay className="fixed inset-0 z-50 bg-black" />
      <Dialog.Content aria-describedby={undefined}
        onOpenAutoFocus={() => { returnFocus.current = document.activeElement instanceof HTMLElement ? document.activeElement : null; }}
        onCloseAutoFocus={(event) => { event.preventDefault(); returnFocus.current?.focus(); }}
        onKeyDown={(event) => {
          if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
            event.preventDefault();
            onSelect((index + (event.key === "ArrowRight" ? 1 : -1) + images.length) % images.length);
          }
        }}
        className="fixed inset-0 z-50 flex h-dvh w-full flex-col bg-black text-white focus:outline-none">
        <Dialog.Title className="sr-only">{name}</Dialog.Title>
        <Dialog.Close aria-label="Close photo viewer" className="absolute right-[max(0.75rem,env(safe-area-inset-right))] top-[max(0.75rem,env(safe-area-inset-top))] z-10 flex h-12 w-12 items-center justify-center text-white drop-shadow-[0_1px_3px_rgba(0,0,0,0.8)] focus-visible:outline-2 focus-visible:outline-white"><X className="h-7 w-7" /></Dialog.Close>
        {images.length > 0 && <ZoomPhoto key={`${index}:${images[index]}`} images={images} index={index} name={name} onSelect={onSelect} />}
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>;
}
