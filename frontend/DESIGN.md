---
name: Heritage Luxe
colors:
  background: '#F6F3EA'
  parchment: '#F3EEE4'
  muted-background: '#EFE8DC'
  surface: '#FBF9F4'
  surface-soft: '#F8F5EE'
  section-alt: '#F1E9D8'
  ink: '#2D2A26'
  muted-text: '#6B6257'
  line: '#DED7C8'
  line-strong: '#CFC6B4'
  green: '#184A39'
  green-hover: '#1E5B43'
  gold: '#C6AA62'
  gold-soft: '#E7CF82'
  gold-dark: '#A37D34'
  on-deep: '#F3EFE3'
  on-deep-muted: 'rgba(243, 239, 227, 0.68)'
  accent-brown: '#715A36'
typography:
  display:
    fontFamily: Playfair Display
    weights: [400, 500, 600, 700]
    variable: '--font-display'
  body-ui:
    fontFamily: Montserrat
    weights: [400, 500, 600, 700]
    variable: '--font-sans'
  section-heading:
    fontFamily: Allura
    weights: [400]
    variable: '--font-allura-heading'
rounded:
  xs: 0.125rem
  sm: 0.25rem
  md: 0.375rem
  lg: 0.5rem
  xl: 0.75rem
spacing:
  container-max: 2560px
  gutter-mobile: 16px
  gutter-tablet: 16px
  section-top-mobile: 40px
  section-top-desktop: 64px
  compact-section-top-mobile: 24px
  compact-section-top-desktop: 40px
---

## Scope and source of truth

This document describes the current frontend implementation, including intentional exceptions. It does not prescribe changes to backend invoices or email templates. Component-specific classes can override the shared defaults.

Build rules live in [MASTER.md](design-system/MASTER.md). Primary sources are [design tokens](src/styles/tokens.css), [global styles](src/app/globals.css), [font loading](src/app/layout.tsx), [typography](src/components/ui/typography.tsx), and [theme values for inline styles](src/lib/theme.ts).

## Brand and palette

The storefront pairs forest green and muted gold with warm ivory surfaces and product photography. Use shared color tokens rather than adding new hardcoded brand shades.

| Token | Value | Current use |
|---|---|---|
| `--color-green` | `#184A39` | Main green: header, announcement banner, buttons, product names/prices, and dark sections |
| `--color-green-2` | `#1E5B43` | Green button and link hover states |
| `--color-gold` | `#C6AA62` | Navigation text/icons, dividers, outlines, badges, and gold buttons |
| `--color-gold-soft` | `#E7CF82` | Light gold highlights and hover states |
| `--color-gold-dark` | `#A37D34` | Gold text and decoration on pale surfaces, including checkout labels and the error screen |
| `--color-ink` | `#2D2A26` | Default body text and headings without a green override |
| `--color-muted` | `#6B6257` | Secondary text |
| `--color-on-deep` | `#F3EFE3` | Light text on green sections |

`--color-green-nav`, `--color-deep`, and `--color-deep-2` resolve to the main green. `--color-accent-green` resolves to hover green, and `--color-accent-gold` resolves to muted gold. The banner and navbar currently share the same green.

The pale mobile profile backgrounds (`#EAF4F1`, `#F7FAF6`), admin chart/status colors, and Google sign-in logo colors are separate from the two-color brand green palette. Admin surfaces also have their own warm neutral tokens in `globals.css`.

## Typography

The layout loads Playfair Display, Montserrat, and Allura from Google Fonts. The main homepage hero uses Playfair Display Semibold. Section headings use Allura Regular with a 0.3px stroke, and product names use Montserrat.

| Element | Font and weight | Size and color |
|---|---|---|
| Default body/UI | Montserrat; weight set per component | Warm charcoal by default |
| Shared `HeroHeading` | Allura, 400 by default. The homepage hero uses Playfair Display, 600. | Default: 2.5rem / 3.4rem / 4.5rem / 5.25rem across base/sm/md/lg; charcoal, or light text when inverse |
| Small `HeroHeading` | Allura, 400 | 2rem / 2.6rem / 3.4rem / 3.9rem across base/sm/md/lg |
| Shared `SectionHeading` | Allura, 400 | Default: 1.9rem / 2.4rem / 2.65rem across base/md/lg; main green |
| Large `SectionHeading` | Allura, 400 | 2.2rem / 2.75rem / 3.25rem across base/md/lg |
| Explore heading | Allura, 400 | 2rem, then 2.5rem at md; main green |
| Product card name | Montserrat, 400 | 1.05rem, then 1.25rem at sm; main green |
| Product card price | Montserrat, 600 | 14px, then 16px at sm; main green |
| Desktop navigation | Montserrat, 600 | 17px, uppercase, 0.1em tracking; muted gold |
| Desktop submenu | Montserrat; View all uses 600 | 16px with 20px line height; muted gold |
| Announcement marquee | Montserrat, 600 | 13px with 20.5px line height, uppercase, 0.22em tracking; light text |
| Kicker labels | Montserrat, 600 | 11px, uppercase, 0.24em tracking; muted, gold, or inverse-muted |
| Newsletter heading | Allura, 400 | `clamp(1rem, 5vw, 3rem)`, no wrapping; light text |

Shared hero headings use -0.02em tracking and 1.08 line height. Shared section headings use -0.01em tracking and 1.12 line height. Their inverse variant uses light text. “Signature Moods & Collections” uses the shared section-heading component.

Product names and prices in cards, collection listings, detail pages, wishlist cards, and bag/cart use main green. Quick view is an exception: its name remains charcoal and its price uses muted gold. Order IDs and shipment tracking codes can use the system monospace stack.

## Logo

[BrandLogo](src/components/brand-logo.tsx) is shared by the navbar and footer. Both use `/Sudattas-Horizontal-Allura.png`, which also supplies the sign-in and admin logo placements and the organization metadata.

The metallic finish is a separate decorative layer masked to the PNG. Its 175-degree gradient uses these stops:

`#966128 0% → #B88B2C 20% → #D3AF37 34% → #FFF0B5 46% → #EFD27C 52% → #B7832E 64% → #D6AA47 80% → #F3DC8D 100%`

These colors belong to the logo finish, not the general UI gold palette. The gradient background is sized to 160% × 180%. Current animation moves its background position from `20% 20%` to `80% 80%` and back over 18 seconds, repeating with ease-in-out. Reduced motion holds it at `50% 50%`. The logo shape remains stationary.

Navbar logo height is 48px on mobile and 64px from lg upward, with automatic width. The footer logo is 288px wide, constrained to its container, with proportional height. Both are accessible home links; the decorative overlay is hidden from assistive technology.

## Navigation and dropdowns

The header is sticky with a green background. Desktop navigation appears at lg (1024px); mobile uses a centered logo, menu toggle/drawer, and separate bottom utilities.

Desktop order is Home, Categories, New Arrivals, logo, Moods, Explore, About Us. The navigation spans the full grid width below 2xl (1536px), with action buttons on a second row at the right. At 2xl, the navigation occupies the middle column between equal flexible side columns and the actions sit on the right in the same row. Desktop wrapper vertical padding is 2px on each side.

Categories and Moods use horizontal, wrapping dropdown lists. Items occupy the left flexible area; View all and its right arrow sit at the far right. The panel attaches directly beneath the navigation, with an inset 1px gold divider and no separate card border or box-style item hover background. Links use animated gold underlines and light-gold hover text.

Dropdowns open on hover or click. Arrow Down opens and focuses the first available item; Tab follows normal focus order; Escape closes and returns focus to the trigger. Outside pointer interaction and focus leaving the dropdown close it. Pointer leave schedules a 180ms close, retaining the panel while focus remains inside. Closed panels are inert and hidden from assistive technology.

Panel height, opacity, and a 12px vertical offset animate over 400ms. The chevron rotates through 180 degrees over 400ms. Reduced motion disables these transitions. Lists use the same listed-only filter endpoint/cache key as the mobile menu. Categories link to collection slugs; moods set the pending mood and navigate to the shop section. Loading and retry states are included.

The announcement marquee scrolls continuously over 40 seconds and pauses on hover. Its 6px vertical padding and 20.5px line height keep the banner compact.

## Layout, surfaces, and shapes

The outer storefront layout owns viewport height with a flex column containing the navbar and growing route content. Standard routes use `PageShell`; custom compositions use `storefront-page` and `storefront-page-content`. Route wrappers must not add their own full-viewport minimum height. Shared vertical spacing comes from `--storefront-page-space`, and empty/status panels use `storefront-state-panel` with `--storefront-state-padding`. Both scale with available screen height after the measured navbar and fixed bottom controls. Bottom navigation and checkout clearance are reserved once by the outer layout. New pages using these primitives inherit the sizing without page-specific height calculations or resolution overrides; standalone admin/gate screens and fixed fullscreen overlays retain their own viewport sizing.

The shared container is fluid up to 2560px with 16px horizontal gutters. The `Section` primitive supplies top padding of 40px on mobile and 64px from md (768px), or 24px/40px in compact mode. Full-width sections omit container constraints; individual sections can override padding. There is no universal 12-column grid or mandatory 80px section spacing.

The main background is ivory (`#F6F3EA`); surface panels use `#FBF9F4`, soft surfaces use `#F8F5EE`, and alternate sections use `#F1E9D8`. Lines use `#DED7C8` or the stronger `#CFC6B4`. Dark sections use green with light text.

Radius tokens range from 2px to 12px. Components also use Tailwind radii, larger custom corners, and circular navigation controls. Action buttons are never pill-shaped. Product images commonly use a 2:3 aspect ratio and subtle rounded borders.

Soft and subtle shadows use charcoal at 5–6% opacity. Action and lift shadows use main green at 12–14%; focused controls use a green ring at 32%. Individual overlays and checkout panels can use larger shadows.

## Controls and commerce components

- Shared buttons use Montserrat, semibold uppercase text, 0.14em tracking, rounded-md corners, focus rings, and disabled opacity. Default and small are at least 44px high, large is 48px, and icon buttons are 44px square. Shape and size come from the `--control-*` tokens and are the same on desktop and mobile.
- Primary buttons use main green with white text and hover green on interaction. Outline buttons use surface backgrounds and stronger neutral borders, changing to a gold border/green text on hover. Gold buttons use brand gold with charcoal text. Ghost buttons use a transparent background with a soft-surface hover.
- The shared input is a 44px-high bordered surface field with rounded-md corners. Focus changes its border to green, background to white, and adds a focus ring. Profile fields additionally use floating labels; not all forms use underline-only fields.
- Product cards emphasize photography, with names and prices below. Detail pages use larger type; quick-view styling retains the color exception documented above.
- Filters combine bordered sections, checkbox rows, rounded hover surfaces, and green range tracks. They are not universally borderless chips.
- The footer uses the shared metallic logo, a four-column grid from md, and light/muted text on green. The newsletter section uses the single-line Montserrat heading and a gold subscription action.

## Maintaining this document

Update this document when shared tokens, font assignments, logo effects, breakpoints, or interaction styles change. Verify against the current code rather than earlier design proposals. Keep component exceptions explicit, and keep `src/lib/theme.ts` aligned with CSS tokens when changing shared colors.

Errors, invalid inputs, failed notifications, and destructive actions use the shared `--color-error` token (`#7A1F2B`, maroon). On green surfaces they use `--color-error-on-deep` (soft gold), because maroon is unreadable there.
