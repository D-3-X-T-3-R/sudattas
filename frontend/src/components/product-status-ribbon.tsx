export function ProductStatusRibbon({ soldOut, id }: { soldOut: boolean; id?: string }) {
  const label = soldOut ? "Out of stock" : "New";

  return (
    <svg
      id={id}
      role="img"
      aria-label={label}
      width="68"
      height="68"
      viewBox="0 0 68 68"
      className="product-status-ribbon"
      style={{ position: "absolute", top: 0, left: 0, zIndex: 1, pointerEvents: "none" }}
    >
      <polygon
        points="0,44.7 44.7,0 67.3,0 0,67.3"
        fill={soldOut ? "var(--color-ivory, #F6F3EA)" : "var(--color-gold-soft, #E7CF82)"}
      />
      <text
        aria-hidden="true"
        x="28"
        y="28"
        textAnchor="middle"
        dominantBaseline="central"
        transform="rotate(-45 28 28)"
        fontSize="8"
        fontWeight={soldOut ? 600 : 700}
        letterSpacing={soldOut ? "0.08em" : "0.12em"}
        textLength={soldOut ? 64 : undefined}
        lengthAdjust={soldOut ? "spacingAndGlyphs" : undefined}
        fill={soldOut ? "var(--color-ink, #2D2A26)" : "var(--color-green, #184A39)"}
      >
        {label.toUpperCase()}
      </text>
    </svg>
  );
}
