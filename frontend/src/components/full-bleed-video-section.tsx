"use client";

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { useReducedMotion } from "framer-motion";
import { Button } from "@/components/ui/button";
import { HeroHeading, Kicker } from "@/components/ui/typography";
import { cn } from "@/lib/utils";
import { COMPACT_VIEWPORT } from "@/lib/breakpoints";
import { storefrontVideoPoster as posterFor } from "@/lib/storefront-media";

const MOBILE_VIDEO_QUERY = COMPACT_VIEWPORT;

function subscribeToMobileViewport(onChange: () => void) {
  const query = window.matchMedia(MOBILE_VIDEO_QUERY);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}

function isMobileViewport() {
  return window.matchMedia(MOBILE_VIDEO_QUERY).matches;
}

const CROSSFADE_SEC = 0.6;
const connection = () => (navigator as Navigator & { connection?: EventTarget & { saveData?: boolean } }).connection;
const subscribeToConnection = (update: () => void) => {
  const current = connection();
  current?.addEventListener("change", update);
  return () => current?.removeEventListener("change", update);
};

/**
 * Plays a sequence of clips on a loop with a brief crossfade between each one. Uses two stacked
 * <video> elements ("slots") and swaps which is on top — the back slot is preloaded and starts
 * playing slightly before the front slot ends, so both play simultaneously during the fade.
 */
function PlaylistVideo({ playlist, playing, onPlay }: { playlist: string[]; playing: boolean; onPlay: () => void }) {
  const [slotItem, setSlotItem] = useState<[number, number]>([0, playlist.length > 1 ? 1 : 0]);
  const [front, setFront] = useState<0 | 1>(0);
  const [preloadNext, setPreloadNext] = useState(false);
  const videoRefs = useRef<[HTMLVideoElement | null, HTMLVideoElement | null]>([null, null]);
  const transitioningRef = useRef(false);
  const frontRef = useRef<0 | 1>(0);

  useEffect(() => {
    frontRef.current = front;
    if (!playing) {
      videoRefs.current.forEach((video) => video?.pause());
      return;
    }
    videoRefs.current[front]?.play().catch(() => {});
    // Let an interrupted outgoing clip finish so the next playlist slot is prepared.
    const outgoing = videoRefs.current[front === 0 ? 1 : 0];
    if (transitioningRef.current && outgoing && !outgoing.ended) {
      outgoing.play().catch(() => {});
    }
  }, [front, playing]);

  const triggerCrossfade = (slot: 0 | 1) => {
    if (!playing || transitioningRef.current || slot !== frontRef.current) return;
    const next = videoRefs.current[slot === 0 ? 1 : 0];
    if (!next || next.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) return;
    transitioningRef.current = true;
    const otherSlot: 0 | 1 = slot === 0 ? 1 : 0;
    videoRefs.current[otherSlot]?.play().catch(() => {});
    setFront(otherSlot);
  };

  const handleTimeUpdate = (slot: 0 | 1) => {
    const video = videoRefs.current[slot];
    if (!video || !video.duration) return;
    // Avoid downloading an entire background clip as soon as the section appears.
    if (playing && slot === frontRef.current && video.duration - video.currentTime <= 3) setPreloadNext(true);
    if (video.duration - video.currentTime <= CROSSFADE_SEC) triggerCrossfade(slot);
  };

  const handleEnded = (slot: 0 | 1) => {
    if (slot === frontRef.current && !transitioningRef.current) {
      const otherSlot = slot === 0 ? 1 : 0;
      frontRef.current = otherSlot;
      setFront(otherSlot);
    }
    // This slot just finished and is now in the background — load it with the clip that comes
    // after whatever the other (now-front) slot is showing, so it's ready for its next turn.
    setSlotItem((prev) => {
      const otherSlot: 0 | 1 = slot === 0 ? 1 : 0;
      const next = [...prev] as [number, number];
      next[slot] = (prev[otherSlot] + 1) % playlist.length;
      return next;
    });
    transitioningRef.current = false;
    setPreloadNext(false);
  };

  return (
    <>
      {([0, 1] as const).map((slot) => (
        <video
          key={`slot-${slot}-${slotItem[slot]}`}
          ref={(el) => {
            videoRefs.current[slot] = el;
          }}
          className="absolute inset-0 h-full w-full object-cover transition-opacity ease-linear"
          style={{ opacity: front === slot ? 1 : 0, transitionDuration: `${CROSSFADE_SEC * 1000}ms` }}
          muted
          playsInline
          preload={playing && (front === slot || preloadNext) ? "auto" : "none"}
          poster={posterFor(playlist[slotItem[slot]])}
          aria-hidden="true"
          onPlay={onPlay}
          onTimeUpdate={() => handleTimeUpdate(slot)}
          onEnded={() => handleEnded(slot)}
        >
          <source src={playlist[slotItem[slot]]} type="video/mp4" />
        </video>
      ))}
    </>
  );
}

export interface FullBleedVideoSectionProps {
  id?: string;
  src: string;
  /** Optional alternate source served on small screens (e.g. a portrait-cropped cut of the same clip). */
  mobileSrc?: string;
  /** Sequence of clips played one after another (looping back to the first) on small screens. Takes precedence over mobileSrc. */
  mobilePlaylist?: string[];
  kicker?: string;
  heading: string;
  body?: string;
  ctaLabel?: string;
  onCtaClick?: () => void;
  /** Which side the text panel sits on (and aligns toward) over the video. */
  align?: "left" | "right";
}

export function FullBleedVideoSection({
  id,
  src,
  mobileSrc,
  mobilePlaylist,
  kicker,
  heading,
  body,
  ctaLabel,
  onCtaClick,
  align = "left",
}: FullBleedVideoSectionProps) {
  const section = useRef<HTMLDivElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const [visible, setVisible] = useState(false);
  const [near, setNear] = useState(false);
  const [tabVisible, setTabVisible] = useState(true);
  const [override, setOverride] = useState<boolean | null>(null);
  const [hasStarted, setHasStarted] = useState(false);
  const saveData = useSyncExternalStore(subscribeToConnection, () => Boolean(connection()?.saveData), () => false);
  const reducedMotion = useReducedMotion();
  const isRight = align === "right";
  const isMobile = useSyncExternalStore(subscribeToMobileViewport, isMobileViewport, () => null);
  const hasPlaylist = Boolean(mobilePlaylist?.length);
  const usePlaylist = isMobile && hasPlaylist;
  const waitingForViewport = isMobile === null && (Boolean(mobileSrc) || hasPlaylist);
  const selectedSrc = isMobile ? mobileSrc ?? src : src;
  const wantsPlayback = override ?? (!reducedMotion && !saveData);
  const playing = visible && tabVisible && wantsPlayback;
  const showVideo = near && (wantsPlayback || hasStarted);
  const showSingleVideo = showVideo && !usePlaylist && !waitingForViewport;
  const poster = posterFor(usePlaylist ? mobilePlaylist![0] : selectedSrc);
  useEffect(() => {
    if (!section.current) return;
    const observer = new IntersectionObserver(([entry]) => {
      setVisible(entry.isIntersecting);
      if (entry.isIntersecting) setNear(true);
    });
    observer.observe(section.current);
    const onVisibility = () => setTabVisible(!document.hidden);
    onVisibility();
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);
  useEffect(() => {
    const node = video.current;
    if (!node) return;
    if (!playing) {
      node.pause();
      return;
    }
    let cancelled = false;
    void node.play().catch(() => {
      if (!cancelled) setOverride(false);
    });
    return () => { cancelled = true; };
  }, [playing, selectedSrc, showSingleVideo]);

  return (
    <div ref={section} id={id} className="relative isolate h-[160vh] overflow-clip bg-[var(--color-deep)]">
      {/* Pin the video inside this section; its bounds keep media and copy out of adjacent content. */}
      <div
        className="pointer-events-none sticky top-[var(--site-header-h)] h-[calc(100svh-var(--site-header-h))] w-full overflow-hidden bg-cover bg-center"
        style={near && poster ? { backgroundImage: `url("${poster}")` } : undefined}
      >
        {showVideo && usePlaylist ? (
          <PlaylistVideo playlist={mobilePlaylist!} playing={playing} onPlay={() => setHasStarted(true)} />
        ) : showSingleVideo ? (
          <video
            ref={video}
            key={selectedSrc}
            src={selectedSrc}
            className="absolute inset-0 h-full w-full object-cover"
            muted
            loop
            playsInline
            preload="metadata"
            poster={poster}
            aria-hidden="true"
            onPlay={() => setHasStarted(true)}
          />
        ) : null}
        <div className="absolute inset-0 bg-gradient-to-t from-[var(--color-deep)]/80 via-[var(--color-deep)]/10 to-transparent" />
        <button
          type="button"
          className="pointer-events-auto absolute right-4 top-4 z-10 min-h-11 rounded-full bg-[var(--color-deep)]/80 px-3 py-2 text-xs text-white"
          onClick={() => {
            if (showVideo) setHasStarted(true);
            setOverride(!wantsPlayback);
          }}
        >
          {wantsPlayback ? "Pause video" : "Play video"}
        </button>
        <div
          className={cn(
            "absolute inset-x-0 bottom-0 px-6 pt-8 text-center lg:px-12 lg:pt-12 lg:pb-12",
            "pb-[calc(var(--mobile-dock-offset)+0.5rem)]",
            isRight ? "lg:text-right" : "lg:text-left"
          )}
        >
          {kicker ? <Kicker tone="inverse">{kicker}</Kicker> : null}
          <HeroHeading as="h2"
            inverse
            size="sm"
            typeface="allura"
            className={cn("mx-auto max-w-xl", kicker && "mt-3", isRight ? "lg:ml-auto lg:mr-0" : "lg:mx-0")}
          >
            {heading}
          </HeroHeading>
          {body ? (
            <p
              className={cn(
                "mx-auto mt-4 max-w-md text-sm leading-relaxed text-[var(--color-on-deep-muted)] lg:text-base",
                isRight ? "lg:ml-auto lg:mr-0" : "lg:mx-0"
              )}
            >
              {body}
            </p>
          ) : null}
          {ctaLabel ? (
            <Button
              size="lg"
              onClick={onCtaClick}
              className="pointer-events-auto mt-6 rounded-full border-[var(--color-gold)] bg-[var(--color-gold-on-green)] text-[var(--color-deep)] hover:border-[var(--color-gold-soft)] hover:bg-[var(--color-gold-soft)]"
            >
              {ctaLabel}
            </Button>
          ) : null}
        </div>
      </div>
    </div>
  );
}
