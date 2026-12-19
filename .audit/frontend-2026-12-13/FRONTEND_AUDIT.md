# Frontend production stabilization audit

**Sudatta’s — 14 December 2026 (Asia/Calcutta)**  
Repository: `D:/personal/sudattas`  
Baseline commit: `cde04c192f64426a0ae6aea80bbc472dd952286c`  
Scope: responsiveness, browser/device compatibility, runtime recovery, performance, accessibility affecting usability, and release verification. **Audit only; no existing source files were modified.**

## Executive assessment

The frontend has a usable shared architecture and a defined design system, but it is **not ready for cross-device production sign-off on the evidence available**. Several important defects reproduce across all three browser engines. These are primarily shared layout and lifecycle problems, rather than reasons to redesign the site or replace desktop-first development.

The highest-value corrections are shared heading class composition, bounded dialogs, accessible and scrollable navigation, consistent header offsets, resilient storage, and cleanup of global gesture/transition effects. Mobile media delivery also needs substantial attention. Most can be addressed while preserving the existing palette, typography, crops, proportions, interactions, and business APIs.

Two examples demonstrate why checking only horizontal overflow or whether an element is “visible” is insufficient: at 1024px the hero’s shopping actions are below its clipped 800px container; at 844 × 390 the login dialog extends above and below the viewport with no usable internal scrolling. Neither requires a browser-specific CSS hack.

Actual engine differences were reproduced in fetch-error retry handling. A separate secure-context difference explains why checkout can work on desktop localhost but fail on an HTTP LAN address used by a physical phone. Physical Safari/Android behavior, however, was not tested and must not be inferred from desktop browser automation.

**Finding register: 26 items — 17 confirmed defects/control gaps, 4 reproducible compatibility/environment issues, 4 risks requiring additional validation, and 1 optional improvement.** Severity distribution: **0 Critical, 11 High, 13 Medium, 2 Low**. “High” describes impact within the stated conditions; it does not mean every visit encounters that issue. Dependency scanner severity is reported separately and is not treated as proven application exploitability.

### Evidence and limits

| Check | Result | What it establishes |
|---|---|---|
| Source inventory | 364 TS/TSX/CSS files; 308 non-test files, 56 test files; 43 page entries, 46 route handlers | Repository-wide inventory and risk-pattern/import review; see source manifest |
| Source preservation | SHA-256 comparison: all 364 inventoried files unchanged | Existing source was preserved |
| ESLint | Passed | Static lint checks, not layout correctness |
| Vitest | 55 files passed, 1 skipped; 157 tests passed, 5 skipped | Existing unit/integration checks; CSS is disabled in jsdom |
| Isolated production build | Passed on retry, including TypeScript and route generation | Buildability with audit configuration; not production runtime validation |
| Existing development server | HTML rendered; tested controls did not hydrate reliably; CSP eval warning and HMR WebSocket failure | A development-environment blocker, not proof that production hydration fails |
| Existing critical commerce E2E | 6 failed during setup/catalog interaction against the reused development server | No passing end-to-end commerce result; these are not six separately established business defects |
| Read-only HTTP route sweep | 43 page paths returned final HTTP 200; 18 protected admin paths redirected to login | No observed HTTP 5xx in this sweep; redirects/streamed error pages and 200 responses are not functional passes |
| Component browser fixtures | 15 engine/viewport combinations completed, plus fault probes | Actual component CSS/DOM behavior under controlled adapters |
| Performance budget script against isolated build | Root JS and largest-chunk checks passed; all 10 route-manifest checks failed | Current metadata thresholds did not pass this build; not a measured Web Vitals failure |
| Dependency audit | 6 affected package nodes: 1 critical, 3 high, 2 moderate | Requires reachability-aware patch review; see C04 |
| Physical devices / authenticated live flows | Not executed | Remain release validation requirements |

The production build used a separate snapshot in this audit directory, with dependency/public-directory junctions and explicit audit environment values; application `.env` files were not copied. Host Node was 24.14.0; CI uses Node 20. The first build stopped with a security-fatal dependency warning after compilation; a second build completed. This does not resolve the dependency advisories.

An isolated `next start` launch was rejected by automatic approval review; the only supplied reason was **“blocked by policy.”** It was not bypassed. Production serving, deployed headers, streaming/hydration, optimized images, live authentication, and payment-provider execution therefore remain unverified.

The browser fixtures imported the actual source components and used fresh compiled Tailwind CSS and the application’s self-hosted fonts. They used React production mode, but adapted `next/link`, `next/image`, navigation, authentication and APIs. They were fulfilled through Playwright request interception, with no fixture HTTP server and no production CSP. Consequently they establish component/layout defects, not complete Next.js integration behavior. Synthetic touch events establish event-handler logic, not native OS gestures.

Engines were Windows headless **Chromium 147.0.7727.15, Playwright WebKit 26.4, Firefox 148.0.2**. Viewports were 320 × 568, 390 × 844, 844 × 390, 1024 × 768 and 1536 × 864. Desktop-resize probes also used 1280 × 720. Firefox narrow-viewport testing is not a simulated mobile Firefox OS. No result is labeled a physical iPhone/Safari pass.

## Architecture, conventions and coverage

The App Router uses a shared root layout, Next fonts, a provider/error-boundary stack, storefront/header composition, domain-specific hooks and views, API route handlers and middleware gating. The design specification is [DESIGN.md](../../frontend/DESIGN.md). Shared primitives include Radix-backed dialogs/selects, custom sheets, shared typography/buttons/inputs, and centralized color/spacing tokens. The desktop navigation breakpoint is 1024px; individual content layouts also change at 768px and other Tailwind breakpoints. Different component breakpoints are not intrinsically defects.

Root-level gesture and animation components affect many routes. Storage and networking have multiple helpers with inconsistent error handling. Header heights, fixed utility stacks and sticky offsets have been implemented separately. These shared surfaces were reviewed before individual page consumers.

| Area | Examination | Remaining validation |
|---|---|---|
| Root layout, providers, middleware, CSP, env, fonts, global CSS | Source trace, compilation, headers/console, route sweep | Clean production hydration and deployed origin configuration |
| Header, mobile navigation, search, login, cookie notice | Source review and three-engine fixture interaction/geometry | Real keyboard, screen reader, toolbar and notch behavior |
| Home, hero, shop/explore, cards, videos | Source/import review, fixture geometry, media metadata, public catalog/image sampling | Real LCP/INP/CLS, low-end decoding/battery, complete production network trace |
| Collections, wishlist, PDP, related products | Source review, shared-component fixtures, sticky/transition/retry/wishlist fault tests | Full App Router navigation, actual optimized image serving, long catalog data |
| Bag, checkout, address, payment and status flows | Active-route trace, forms/hooks/API review, existing tests, isolated payment initialization fault | Authenticated address and payment sandbox journeys on production server |
| Profile/orders/returns/exchanges/support | Shared layouts/forms/dialogs and runtime helper review | Authenticated long-history states, live statuses and provider return journeys |
| Admin dashboard/products/inventory/orders/customers/coupons/payments/refunds/shipments/returns/exchanges/reviews/newsletter/activity/settings | Source inventory and common patterns; sidebar fixture; date conversion reproduction; unauthenticated routing | Authorized data-heavy layouts, uploads/native pickers, mutations and destructive-action dialogs |
| Policy, contact, coming-soon and error pages | Source/layout review and route sweep | Production error/recovery and assistive technology checks |
| Tests, CI, budgets, dependencies and assets | Config/workflow review, lint/unit/build/E2E execution, npm audit, media and remote-image metadata | Clean Linux CI run and production browser/device matrix |

The [source inventory](source-inventory.json) records each scanned file, line count, imports, flags and baseline hash. The [route sweep](route-sweep-results.json) records every page path tested. Inventory/static scanning covers the whole frontend; dynamic coverage is explicitly sampled and is not a claim that every authenticated state or all 49,195 source/test lines received exhaustive manual execution.

### Existing choices worth retaining

- `next/font` self-hosting, shared design tokens, appropriate image aspect-ratio containers, and responsive content grids provide a sound basis.
- Several components already honor reduced motion; some admin dialogs already have bounded flex/scroll layouts. Extend these good patterns instead of replacing them indiscriminately.
- Storefront hooks are bypassed for admin through the storefront provider; an alleged global cart-fetch problem on all admin pages was not established.
- Middleware readiness checking already has an abort timeout. Admin authorization is enforced server-side; client layout visibility is not the security boundary.
- Wide admin tables inside intentional horizontal scrolling containers can be appropriate. A table’s minimum width alone is not a responsive defect.
- The active `/checkout/address` route redirects to `/bag`. The older address view, cart drawer and quick-view modal are not evidence of active customer-flow defects.
- No full mobile-first conversion, UI-framework migration, wholesale component rewrite, or global browser-specific workaround is justified.

## Finding register

Confidence is **High** where a specific source path and deterministic reproduction agree, **Medium** where source establishes a credible failure path but integration/device impact remains unmeasured. Complexity: **Small** = localized change; **Medium** = shared change plus consumer validation; **Large** = several systems/assets and broader validation. These are scope estimates, not delivery commitments. Source links below point to the original files and starting line; additional exact line spans are stated in the text.

### Confirmed defects and release-control gaps

#### D01 — Heading class merging removes intended line heights and clips hero actions

- **Severity / confidence:** High / High.
- **Files and lines:** [typography.tsx:9](../../frontend/src/components/ui/typography.tsx:9), size variants 17–18, merge 46, section heading 53–59 and 84; [utils.ts:4](../../frontend/src/lib/utils.ts:4); [globals.css:252](../../frontend/src/app/globals.css:252); [hero-section.tsx:21](../../frontend/src/components/hero-section.tsx:21).
- **Description / root cause / evidence:** `twMerge` removes earlier `leading-[1.08]` / `leading-[1.12]` when later arbitrary font-size classes conflict. The resulting heading inherits body line-height 1.6. In all three fixtures, the 1024px hero heading is 84px with 134.4px line-height rather than 90.72px. Its panel grows to about 959.55px inside an 800px clipped grid; the first shopping action starts about 804.55px below the grid top. Intrinsic minimum sizing also produces approximately 436/554px columns instead of the intended 30/70 split at this width.
- **Affected environments:** All tested engines; shared heading consumers, especially intermediate desktop widths and enlarged text.
- **Recommended solution:** Compose size and line-height classes so intended leading survives, while preserving intentional caller overrides. Recheck the hero’s intrinsic grid sizing and height cap after this correction; adjust only remaining measured clipping. Preserve fonts, intended leading, layout and palette.
- **Complexity / regression risk:** Medium / Medium because shared text metrics change to their intended values.
- **Validation:** Assert computed leading and CTA bounds/clickability at 320–1536px, breakpoint edges, long headings and 200% text/zoom. Compare approved visual baselines. Evidence: `advanced-results.json`, `fixture-*-1024-hero.png`.

#### D02 — Shared dialogs can extend beyond short viewports without a scroll path

- **Severity / confidence:** High / High.
- **Files and lines:** [dialog.tsx:49](../../frontend/src/components/ui/dialog.tsx:49); [storefront-login-context.tsx:59](../../frontend/src/context/storefront-login-context.tsx:59), 59–63; [bag/page.tsx:564](../../frontend/src/app/bag/page.tsx:564), 614–617 and form 628–776; [profile-authenticated-content.tsx:2064](../../frontend/src/domains/profile/components/profile-authenticated-content.tsx:2064), 2108; [customer-profile-dialog.tsx:45](../../frontend/src/domains/admin/customers/components/customer-profile-dialog.tsx:45), 141.
- **Description / root cause / evidence:** The centered primitive has `overflow-hidden` but no viewport maximum height or default scrolling body. Real login content measures approximately 475.2px high at 844 × 390, starting at y = −42.6 in each engine. A long-content primitive fixture at 390 × 568 measures 738.8px high, starting at y = −85.4. Bag/profile/admin consumers have the same unbounded contract; their authenticated content was not directly exercised.
- **Affected environments:** All engines; mobile landscape, short windows, text enlargement, virtual keyboard and long/error states.
- **Recommended solution:** Give the shared dialog a bounded flex layout with safe margins, nonshrinking header/close region, and a `min-height:0` scrollable content region. Preserve working consumer overrides. `dvh` alone is not a complete virtual-keyboard solution.
- **Complexity / regression risk:** Medium / Medium; inspect existing custom content wrappers to avoid nested-scroll regressions.
- **Validation:** Open every active dialog with maximum realistic content, validation errors and 200% text; keyboard-tab to and activate all actions. Repeat with physical keyboards onscreen, landscape and focus restoration. Evidence: `fixture-results.json`, `advanced-results.json`, landscape login screenshots.

#### D03 — Admin navigation is clipped on short screens and focusable while offscreen

- **Severity / confidence:** High / High.
- **Files and lines:** [admin-shell.tsx:115](../../frontend/src/components/admin-shell.tsx:115), backdrop 114–121, aside 123–129, header 130, navigation 149 and links 157–173.
- **Description / root cause / evidence:** The fixed sidebar’s navigation has neither a constrained scroll region nor `min-height:0`. At 390 × 568, navigation extends to y = 667 and Settings sits at y = 597–651; the header shrinks from its intended 72px to 41px. Closing only translates the sidebar, leaving links and the close button focusable at negative x positions. Escape does not close it and the background remains scrollable.
- **Affected environments:** All engines, mobile admin and short desktop windows; keyboard and assistive technology users.
- **Recommended solution:** Keep the sidebar header from shrinking; make the remaining navigation scrollable. Make the closed mobile panel inert/hidden to interaction without hiding the desktop sidebar. Add focus entry/return, Escape, modal isolation and scroll locking for the open mobile state, using existing primitives where suitable.
- **Complexity / regression risk:** Medium / Medium; preserve desktop navigation behavior and visual dimensions.
- **Validation:** Reach every admin link at 320px width and short heights, tab with the panel closed/open, resize across 768px, rotate, zoom, press Escape and verify restored focus/scroll. Evidence: `advanced-results.json` and admin fixture screenshots.

#### D04 — Storefront sheet survives its breakpoint and does not fully isolate modal focus

- **Severity / confidence:** Medium / High.
- **Files and lines:** [sheet.tsx:49](../../frontend/src/components/ui/sheet.tsx:49), 60–64, 81–86, 120–147; [site-header.tsx:24](../../frontend/src/components/site-header.tsx:24), 24–28 and 74–79; [menu-drawer.tsx:90](../../frontend/src/components/menu-drawer.tsx:90).
- **Description / root cause / evidence:** The custom focus list includes an external toggle and filters inert/ARIA-hidden ancestors, not CSS-hidden elements. Opening at 390px then resizing to 1280px leaves the modal and body lock active while its toggle is hidden. A background button can receive focus while the sheet declares `aria-modal=true`; the background is not made inert. This demonstrates incomplete isolation, not that normal Tab always escapes.
- **Affected environments:** All engines, rotation/resizing, keyboard and assistive navigation.
- **Recommended solution:** Define breakpoint transitions explicitly, normally closing the mobile sheet when desktop navigation becomes active. Exclude hidden focus targets and enforce modal focus/background isolation. Reuse existing Radix behavior or minimally harden this component while preserving its appearance and external close control.
- **Complexity / regression risk:** Medium / Medium, especially exit-animation timing and focus restoration.
- **Validation:** Open/resize/rotate repeatedly, cycle Tab/Shift+Tab, Escape, activate outside focus and inspect accessibility tree. Verify scroll lock is released on exit and route changes. Evidence: `fixture-results.json`, `advanced-results.json`.

#### D05 — Denied browser storage escapes session and consent handling

- **Severity / confidence:** High / High.
- **Files and lines:** [session.ts:16](../../frontend/src/lib/session.ts:16), 16–29 and 42; [cookie-consent.ts:15](../../frontend/src/lib/cookie-consent.ts:15), 15–24; [cookie-consent-banner.tsx:20](../../frontend/src/components/cookie-consent-banner.tsx:20), 20–25; [layout.tsx:79](../../frontend/src/app/layout.tsx:79), provider/error-boundary subtree 79–86.
- **Description / root cause / evidence:** Storage get/set/remove operations are unguarded. `ensureGuestSession` reads before its catch, and consent’s external-store snapshot runs during rendering. Injected `SecurityError` propagates from all three tested helpers in every engine. Consent failure can reach the shared error boundary; guest-cart startup can reject. Standard private browsing is not asserted to fail universally. Browser policy can deny persistence; see [MDN localStorage exceptions](https://developer.mozilla.org/en-US/docs/Web/API/Window/localStorage#exceptions).
- **Affected environments:** Storage-restricted/embedded contexts, user policy and quota failures; all engines under the injected condition.
- **Recommended solution:** Use a small consistent guarded-storage contract, with in-memory guest continuity for the current tab and conservative consent behavior. Do not fabricate persistent consent or repeatedly create new guest sessions after each failed write.
- **Complexity / regression risk:** Medium / Medium; guest-session identity and consent semantics must remain stable.
- **Validation:** Throw on get/set/remove independently, fill quota, reload and switch tabs; verify usable shell, cart identity, error handling and consent choices. Evidence: `advanced-results.json`.

#### D06 — Product-route overlays can remain opaque after storage or route failure

- **Severity / confidence:** High / High for denied storage; Medium for unexercised router-failure variants.
- **Files and lines:** [product-page-transition.ts:49](../../frontend/src/lib/product-page-transition.ts:49), 49–54, 80–112, 120–157, 160–170.
- **Description / root cause / evidence:** `writeOrigin` swallows failed session storage, but transition completion depends on reading that stored origin. Navigation creates body-level image/backdrop nodes; `finishProductPageTransition` returns before cleanup when the origin is absent. With storage writes denied, navigation proceeds and both nodes remain; computed backdrop opacity is **1** in all three engines. There is also no independent route-error/timeout cleanup if the destination never invokes completion. Pointer events pass through, but the content is visually covered.
- **Affected environments:** Animated mobile PDP navigation below 768px; storage restrictions and potentially failed/not-found navigation.
- **Recommended solution:** Keep transient transition state in memory independently of optional persistence. Guarantee cleanup on missing origin, failed/aborted navigation, unmount/route replacement and a bounded fallback deadline. Navigation must not depend on successful decorative animation.
- **Complexity / regression risk:** Medium / Medium; preserve forward/back animation and scroll restoration.
- **Validation:** Deny storage, abort PDP data, navigate to unavailable products, rapidly back/forward, rotate during animation and restore from bfcache. Assert overlay removal and visible usable content. Evidence: `failure-results.json`.

#### D07 — Pull-to-refresh reloads while the finger is still held down

- **Severity / confidence:** High / High for handler behavior.
- **Files and lines:** [mobile-elastic-overscroll.tsx:83](../../frontend/src/components/mobile-elastic-overscroll.tsx:83), 97, 153–168 and listener cleanup 225–233; [layout.tsx:74](../../frontend/src/app/layout.tsx:74), global mounting.
- **Description / root cause / evidence:** Crossing the pull threshold schedules `location.reload()` inside touchmove. Once the timer exists, reset/end paths return rather than allowing cancellation. Synthetic touchstart/touchmove without touchend caused one navigation while still held in all three engines. Global mounting makes unintended reloads relevant to forms and commerce, despite exclusions for directly targeted inputs/dialogs.
- **Affected environments:** Eligible mobile viewport/touch gestures with motion enabled; real gesture competition remains separately unverified.
- **Recommended solution:** Arm on movement, commit only on a qualifying release, cancel on reversal/touchcancel/route change, and suppress refresh during dirty or in-progress commerce state. Keep existing visual feedback if retained; use native behavior where it meets the product requirement.
- **Complexity / regression risk:** Medium / Medium–High due to global gesture interaction.
- **Validation:** Hold beyond threshold, reverse, cancel, multi-touch, nested scrollers, top-of-form margins and active checkout. No reload before release and no data loss. Repeat on physical devices. Evidence: `failure-results.json`.

#### D08 — Hardcoded offsets disagree with actual header height

- **Severity / confidence:** Medium / High.
- **Files and lines:** [product-detail-view.tsx:66](../../frontend/src/components/product-detail-view.tsx:66), 227; [profile-authenticated-content.tsx:1097](../../frontend/src/domains/profile/components/profile-authenticated-content.tsx:1097); [header.tsx:157](../../frontend/src/components/header.tsx:157), desktop composition and search 238; [globals.css:178](../../frontend/src/app/globals.css:178); [use-header-height.ts:10](../../frontend/src/hooks/use-header-height.ts:10).
- **Description / root cause / evidence:** PDP/profile use 96px sticky offsets. At 1024px the actual header is 145.5px high; the scrolled PDP gallery starts at 96px, overlapping by 49.5px in each engine. Mobile search starts at 72.8px plus safe-area while the fixture header is 89.5px; mobile anchor scroll padding assumes only 56px. A measured-header hook exists but is used selectively and queries a generic `header`.
- **Affected environments:** Intermediate desktop widths, mobile search/anchors, font/text changes.
- **Recommended solution:** Observe the specifically identified storefront header once and expose its height through a shared CSS property. Derive sticky/search/anchor offsets from that value plus existing design gaps. Keep admin’s independent header contract.
- **Complexity / regression risk:** Medium / Medium; initial render and resize behavior need checking.
- **Validation:** Scroll PDP/profile/anchors and open search at breakpoint edges, after font load and zoom, with announcements present. Assert no unintended header overlap. Evidence: `failure-results.json`, fixture geometry.

#### D09 — Continuous motion and some interactions ignore reduced-motion preferences

- **Severity / confidence:** Medium / High.
- **Files and lines:** [globals.css:514](../../frontend/src/app/globals.css:514), 519–526; [header.tsx:74](../../frontend/src/components/header.tsx:74); [sheet.tsx:130](../../frontend/src/components/ui/sheet.tsx:130), 130–133; [full-bleed-video-section.tsx:36](../../frontend/src/components/full-bleed-video-section.tsx:36), 78 and 140–144; [carousel.tsx:17](../../frontend/src/components/ui/carousel.tsx:17), smooth scrolling calls.
- **Description / root cause / evidence:** The announcement runs a 40-second infinite animation and pauses only on hover. With reduced motion enabled it still reports `announcement-marquee`; the outer sheet spring does not consume the preference passed to menu subsections. Videos auto-play without a user pause mechanism; carousel scrolling is always smooth. Other components already implement reduced motion, so the behavior is inconsistent.
- **Affected environments:** All engines; touch, keyboard and reduced-motion users.
- **Recommended solution:** Use a static presentation under reduced motion, disable unnecessary sheet/carousel movement, and provide an accessible pause/play mechanism for continuing nonessential motion. Preserve the normal visual presentation. Hover-only pause is insufficient for users without hover; see [WCAG Pause, Stop, Hide](https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide).
- **Complexity / regression risk:** Medium / Low–Medium.
- **Validation:** OS preference before load and while open, keyboard-only pause, touch pause, videos rejected by autoplay policy, and screen-reader announcement duplication. Evidence: `fixture-results.json`, `advanced-results.json`.

#### D10 — Mobile video sources and loading policy impose avoidable network/decoder load

- **Severity / confidence:** High / High for asset sizes/loading policy; actual device performance unmeasured.
- **Files and lines:** [storefront.tsx:150](../../frontend/src/components/storefront.tsx:150), 150–157 and 179–185; [full-bleed-video-section.tsx:28](../../frontend/src/components/full-bleed-video-section.tsx:28), 36–45, 69–84 and 130–145. Assets: `public/videos/IMG_6700.MP4`, `IMG_6701.MP4`, `IMG_6704.MP4`, `block_print_story_original.MP4`.
- **Description / root cause / evidence:** Mobile playlist clips are 10,778,326 + 8,648,312 + 18,323,609 bytes, approximately 22.6–24.1Mbps, 1078 × 1920 at 60fps. Alongside the 6,382,865-byte block-print clip, a full mobile cycle represents about **44.1MB of source media**. This is not claimed as measured first-load transfer. Two playlist slots preload automatically, playback starts on mount, and there is no viewport/visibility gating, poster fallback or meaningful handling of rejected playback. Sources are H.264 High/yuv420p; codec incompatibility itself was not established.
- **Affected environments:** Most materially mobile data, low-end devices, constrained networks, background tabs and autoplay-restricted browsers.
- **Recommended solution:** Encode measured responsive renditions preserving the existing crop, color and sequence; preload only the active/next necessary clip near visibility, pause offscreen/background, and provide poster/manual playback for unavailable playback or reduced-data/motion preference. Avoid adding streaming infrastructure without evidence it is needed.
- **Complexity / regression risk:** Medium–Large / Medium; visual quality and crossfade sequencing must be preserved.
- **Validation:** Compare output quality side by side; measure cold/warm transferred bytes, decoder activity, time to first frame, stalls and battery/thermal behavior on real low-end hardware. Test rejected `play()` and failed sources. Evidence: `media-metadata.json`.

#### D11 — Product image helpers disable responsive optimization for the actual R2 catalog

- **Severity / confidence:** High / High for bypass and asset size; user-visible speed impact requires measurement.
- **Files and lines:** [product-card.tsx:18](../../frontend/src/components/product-card.tsx:18), 18–27 and 83–96; [product-detail-view.tsx:43](../../frontend/src/components/product-detail-view.tsx:43), 43–50, 87 and 101; [wishlist-grid.tsx:164](../../frontend/src/components/wishlist-grid.tsx:164); [storefront-collection-page-content.tsx:568](../../frontend/src/components/storefront-collection-page-content.tsx:568); [next.config.ts:72](../../frontend/next.config.ts:72), image allowlist.
- **Description / root cause / evidence:** Helpers mark external product images other than Unsplash as `unoptimized`, including the configured R2 origin. Three live public samples returned 136,814, 2,215,701 and 2,387,346 bytes; the latter two were PNGs. No Cache-Control header was observed in those HEAD responses, which does not by itself prove the CDN never caches. Card `sizes` also assumes 25vw desktop despite three-column consumers. The image adapter fixture does not validate Next’s actual optimizer.
- **Affected environments:** Catalog/PDP/wishlist on all engines, especially narrow screens and slow networks.
- **Recommended solution:** Establish one image-source policy using existing Next optimization or proven CDN renditions/thumbnail data. Verify origin access, signed URLs and color/quality before enabling it. Set `sizes` to actual grid widths and avoid unnecessary mobile hover-image transfer. Do not blindly optimize every remote URL.
- **Complexity / regression risk:** Medium / Medium; image identity, quality, cache and optimizer deployment matter.
- **Validation:** Production `srcset/currentSrc`, response bytes/cache, DPR 1/2/3, grid breakpoints, LCP image priority, failed image fallback and visual quality. Evidence: `catalog-image-sample.json`.

#### D12 — Coupon default start time is shifted by the browser’s timezone offset

- **Severity / confidence:** Medium / High.
- **Files and lines:** [coupon-create-form.tsx:9](../../frontend/src/domains/admin/coupons/components/coupon-create-form.tsx:9), 9–12, 23, 39 and datetime input 106.
- **Description / root cause / evidence:** `toISOString().slice(0,16)` produces UTC clock fields for a local datetime input; submission interprets them as local before converting back to UTC. At noon India time, the input defaults to 06:30 and submits 01:00Z instead of 06:30Z: a −5.5-hour shift. The same expression reproduced in all engines with Asia/Kolkata timezone. No real coupon was created.
- **Affected environments:** Admin coupon creation in non-UTC operating-system/browser timezones; DST boundaries also need coverage.
- **Recommended solution:** Populate local datetime controls from local date fields, then convert according to the existing API contract. If the business uses a fixed store timezone, make that contract explicit rather than silently relying on the operator’s OS.
- **Complexity / regression risk:** Small / Low–Medium, depending on timezone contract.
- **Validation:** UTC, India, negative offsets and DST transitions; assert intended instant in request payload and subsequent display. Evidence: `failure-results.json`.

#### D13 — Admin border color token uses invalid mixed RGB syntax

- **Severity / confidence:** Low / High.
- **Files and lines:** [globals.css:122](../../frontend/src/app/globals.css:122), comma-separated RGB token; [globals.css:162](../../frontend/src/app/globals.css:162), `--admin-border-subtle`; [admin-shell.tsx:126](../../frontend/src/components/admin-shell.tsx:126), consuming border.
- **Description / root cause / evidence:** Substitution produces `rgb(198, 170, 98 / 0.32)`, mixing legacy commas with modern slash alpha. `CSS.supports` rejects it in all engines; the sidebar border resolves to the inherited/current dark color instead of the intended translucent gold.
- **Affected environments:** All engines and admin consumers of this token.
- **Recommended solution:** Correct this token using compatible comma syntax, e.g. `rgba(var(--color-gold-rgb), 0.32)`. Do not globally change the base token’s delimiter without checking other consumers.
- **Complexity / regression risk:** Small / Low.
- **Validation:** Computed color and admin visual comparison in three engines. Evidence: `failure-results.json`.

#### D14 — An older failed wishlist request can undo a later successful selection

- **Severity / confidence:** Medium / High.
- **Files and lines:** [use-storefront-wishlist.ts:50](../../frontend/src/domains/storefront/hooks/use-storefront-wishlist.ts:50), optimistic update 51–53, request 56–60, rollback 67–68.
- **Description / root cause / evidence:** Each request closes over its earlier wishlist value; there is no per-product sequencing or protection against stale rollback. Three rapid toggles send POST, DELETE, POST. After the latter two succeed the current selection is true; when the first request later fails, rollback changes it to false. This reproduced in all three engines with controlled responses to the actual hook.
- **Affected environments:** Authenticated wishlist, rapid taps/clicks, latency or reordered failures across devices.
- **Recommended solution:** Serialize/coalesce operations per product or track mutation generations and reconcile authoritative state; an obsolete failure must not overwrite newer intent. Preserve responsive optimistic feedback and existing endpoints.
- **Complexity / regression risk:** Medium / Medium; server ordering and success notifications need consideration.
- **Validation:** Interleave success/failure/401/timeout responses in several orders, double/triple tap, navigate away and reauthenticate. Verify both UI and eventual server state. Evidence: `race-results.json`, `race-probes.cjs`.

#### D15 — The frontend-only critical CI job cannot use its production health-check bypass

- **Severity / confidence:** High / High for configuration contradiction; clean CI execution remains required.
- **Files and lines:** [.github/workflows/frontend-ci.yml:123](../../.github/workflows/frontend-ci.yml:123), 125–138; [playwright.config.ts:43](../../frontend/playwright.config.ts:43); [storefront-readiness.ts:89](../../frontend/src/lib/storefront-readiness.ts:89), 95–102.
- **Description / root cause / evidence:** The job intentionally starts no real backend and sets `SKIP_STOREFRONT_BACKEND_HEALTH_CHECK=1`; Playwright starts `next start`, where NODE_ENV is production. The bypass is explicitly honored only outside production. Browser `page.route` mocks cannot satisfy middleware’s server-side health fetch. The expected result without an independent healthy backend is the gated storefront rather than the catalog needed by the test. This is separate from the observed reused-dev-server failures.
- **Affected environments:** Frontend-only critical commerce CI job and equivalent local production test runs.
- **Recommended solution:** Supply a deterministic local backend/readiness fixture or equivalent server-side test dependency while preserving the production readiness guard. Assert storefront readiness and successful hydration before commerce tests; do not mistake an HTTP 200 coming-soon page for readiness.
- **Complexity / regression risk:** Medium / Low–Medium if production gating remains untouched.
- **Validation:** Run the clean CI job with no existing processes, then deliberately fail readiness and prove that the test catches it. Confirm test mocks reach the correct client/server boundaries.

#### D16 — Browser CI omits WebKit/Gecko and does not guard visual/reflow behavior

- **Severity / confidence:** Medium / High.
- **Files and lines:** [playwright.config.ts:28](../../frontend/playwright.config.ts:28), 28–40, artifacts 24–26; [.github/workflows/frontend-ci.yml:123](../../.github/workflows/frontend-ci.yml:123), 128, 253 and 278; [journey-paths.spec.ts:378](../../frontend/tests/e2e/journey-paths.spec.ts:378), 378–388; [vitest.config.ts:6](../../frontend/vitest.config.ts:6), CSS disabled at 9.
- **Description / root cause / evidence:** The project selects Chromium desktop or Chromium using an iPhone descriptor. That does not run Safari/WebKit. CI installs Chromium only and disables failure artifacts for these jobs. Narrow-screen visibility checks do not catch off-viewport/clipped actions, computed CSS errors, keyboard overlap or engine differences. Unit tests with CSS disabled cannot fill this gap.
- **Affected environments:** All releases; browser/device regressions can escape current checks.
- **Recommended solution:** Extend existing Playwright projects to three engines, add meaningful geometry/focus/visual assertions for shared primitives and critical pages, and retain failed-test traces/screenshots. Keep representative journeys; scenario catalog size is not equivalent to unique executed browser flows.
- **Complexity / regression risk:** Medium / Low application risk; manageable CI duration/flakiness risk.
- **Validation:** Introduce controlled failing fixtures for hero clipping, dialog overflow and network retry mismatch; verify the new checks fail for the right reason and pass consistently after remediation.

#### D17 — Performance gates omit route payload/media and currently fail metadata thresholds

- **Severity / confidence:** Medium / High for gate design; Medium for portability of measured manifest failures.
- **Files and lines:** [check-frontend-performance-budgets.mjs:52](../../scripts/check-frontend-performance-budgets.mjs:52), 58–79, 82–105 and 124.
- **Description / root cause / evidence:** The script caps root JS at 900KiB and the largest static chunk at 9000KiB; per-route caps measure client-reference-manifest metadata, not route-delivered JS or media. On the isolated build, root JS is 542.47KiB and the largest chunk 484.88KiB, both passing; all 10 metadata checks fail, e.g. home 53.67KiB versus 43KiB. Snapshot paths/junctions, platform and Node version can affect metadata, so this is not asserted to reproduce identically in Linux CI. Video and image problems can pass these gates entirely.
- **Affected environments:** CI performance assurance across storefront/admin routes.
- **Recommended solution:** Keep useful structural checks but distinguish metadata from user transfer. Measure actual cold route JS/CSS/media, compression, requests and rendering under a pinned production setup. Diagnose existing threshold failures on the normal CI checkout before changing budgets; do not merely raise them to green.
- **Complexity / regression risk:** Medium / Low application risk.
- **Validation:** Clean Linux build plus browser network trace for home/PDP/bag/profile/admin. Verify a deliberate route-only JS or media increase is detected. Evidence: `budget-results.log`, `budget-audit.mjs` (only build-path resolution adapted).

### Reproducible compatibility and environment issues

#### C01 — Network retries differ by engine because error messages are matched as strings

- **Severity / confidence:** Medium / High.
- **Files and lines:** [network-resilience.ts:36](../../frontend/src/lib/network-resilience.ts:36), classifier 36–47, catch/retry 74–80; callers include [session.ts:52](../../frontend/src/lib/session.ts:52).
- **Description / root cause / evidence:** The classifier accepts “fetch failed” and “networkerror”, but not Chromium’s “Failed to fetch” or WebKit’s “Load failed”. Aborting the same request with one configured network retry produced **one attempt in Chromium, one in WebKit, two in Firefox**.
- **Affected environments:** Fetch failures in the shared helper; all engines, with different recovery behavior.
- **Recommended solution:** Classify browser fetch failures semantically, distinguish intentional AbortError and invalid requests, and apply retries only where safe/idempotent. Do not solve this by blindly retrying every TypeError or mutation.
- **Complexity / regression risk:** Small–Medium / Medium because retry policy can duplicate unsafe writes if broadened incorrectly.
- **Validation:** Real browser aborted requests, offline transitions, DNS/network failure, cancellation, 429 and mutation idempotency. Evidence: `advanced-results.json`.

#### C02 — Checkout remains busy when randomUUID is unavailable on an insecure origin

- **Severity / confidence:** Medium / High. Checkout impact is severe under this condition, but normal HTTPS production is not the tested failure environment.
- **Files and lines:** [use-razorpay-checkout.ts:136](../../frontend/src/hooks/use-razorpay-checkout.ts:136), busy state 136–138, UUID 143 and try block 149.
- **Description / root cause / evidence:** The hook marks checkout busy and invokes `crypto.randomUUID()` before entering its try/recovery block. On an HTTP non-localhost origin it is unavailable; all three engines threw and remained at `paymentLoading=true`, “Processing...”. Desktop localhost can be trustworthy while a phone’s HTTP LAN URL is not. [MDN documents randomUUID’s secure-context requirement](https://developer.mozilla.org/en-US/docs/Web/API/Crypto/randomUUID).
- **Affected environments:** HTTP LAN/device previews and insecure deployments; not an established HTTPS-production defect.
- **Recommended solution:** Use HTTPS for representative physical-device testing and production. Bring initialization under guaranteed error cleanup and feature detection; if insecure preview support is required, use an appropriate collision-resistant fallback based on supported crypto APIs. Do not use weak random payment idempotency identifiers.
- **Complexity / regression risk:** Small / Low–Medium; keep existing idempotency semantics.
- **Validation:** HTTPS, localhost HTTP and LAN HTTP; simulate unavailable crypto and verify recovery without placing an order. Repeat payment double-submit protection tests. Evidence: `advanced-results.json`.

#### C03 — Development CSP is incompatible with required debugging eval; bootstrap also remains unresolved

- **Severity / confidence:** Medium / High for CSP mismatch; Medium/undetermined for complete hydration cause.
- **Files and lines:** [next.config.ts:26](../../frontend/next.config.ts:26), 26–34 and 57–66; [globals.css:171](../../frontend/src/app/globals.css:171), diagnostic portal suppression.
- **Description / root cause / evidence:** The same script policy is returned in development and production and excludes eval. The development browser console reports the violation; Next’s [official CSP guidance](https://nextjs.org/docs/app/guides/content-security-policy#development-environment) requires eval for development debugging. Tested controls remained inert and the HMR WebSocket failed. Bypassing CSP removed the eval warning but did **not** restore hydration, so CSP alone is not claimed as the root cause of the whole bootstrap failure. The global `nextjs-portal` hiding rule also reduces diagnostic visibility.
- **Affected environments:** Current development server and possibly device/tunnel previews; production impact is not established.
- **Recommended solution:** Make the documented eval allowance development-only, keep production restrictions, restore useful development diagnostics, and independently investigate HMR/asset/bootstrap delivery and origin forwarding. Validate the exact phone URL/proxy rather than changing browser code to compensate for a broken preview.
- **Complexity / regression risk:** Small for CSP, Medium for investigation / Low if environment separation is explicit.
- **Validation:** Clean dev startup and production startup separately, console/CSP events, HMR reconnect, real control interaction, direct localhost and intended HTTPS device preview. Evidence: `probe-results.json`, `e2e.log`.

#### C04 — Installed runtime dependencies include applicable patched defects

- **Severity / confidence:** High / High for installed versions and local NextAuth throw; Medium for deployment exposure.
- **Files and lines:** [package.json:31](../../frontend/package.json:31), Next 16.4.3 and next-auth range at 32; [middleware.ts:177](../../frontend/src/middleware.ts:177), getToken calls 177 and 188; [next.config.ts:72](../../frontend/next.config.ts:72), active image-optimizer configuration. [package-lock.json:8661](../../frontend/package-lock.json:8661) resolves next-auth 4.24.13.
- **Description / root cause / evidence:** Local `getToken` from the installed next-auth package throws `URIError: URI malformed` for a malformed Bearer value, before token decoding recovery; middleware awaits it without local handling. The [reviewed advisory](https://github.com/advisories/GHSA-xmf8-cvqr-rfgj) identifies 4.24.15 as patched. Next 16.4.3 is also below the [16.4.5 image-optimizer fix](https://github.com/advisories/GHSA-7qx7-33qx-rqx2) relevant to self-hosted optimizer exposure. No attack was sent to the running app and no exploit or account takeover was demonstrated.
- **Affected environments:** Middleware requests reaching these token checks; self-hosted image optimization where advisory prerequisites hold.
- **Recommended solution:** Review and apply compatible patched releases after approval, aligning relevant Next tooling and lockfile, then triage remaining npm advisories by reachable use. Audit reports six package nodes including lodash, source-map-js, uuid and zod. The aggregate critical next-auth label includes advisories whose multi-provider/email prerequisites were not established for this Google-only configuration. Do not blindly run `npm audit fix --force` or migrate auth architecture.
- **Complexity / regression risk:** Medium / Medium; authentication, middleware and image behavior need regression coverage.
- **Validation:** Malformed-header unit test, valid/expired auth and sign-out, admin boundaries, OAuth sandbox flow, optimized images, build and browser smoke. Evidence: `npm-audit.json` and local package-level reproduction; deployment-specific exploitability remains untested.

### Potential risks requiring further validation

#### R01 — Stalled network/script operations lack bounded application recovery

- **Severity / confidence:** High / Medium.
- **Files and lines:** [network-resilience.ts:11](../../frontend/src/lib/network-resilience.ts:11), sleep, Retry-After 15–25 and fetch 62; [api-envelope.ts:102](../../frontend/src/lib/api-envelope.ts:102), auth refresh and fetch 151; [use-razorpay-checkout.ts:45](../../frontend/src/hooks/use-razorpay-checkout.ts:45), script load 45–55 and await 227; [middleware.ts:82](../../frontend/src/middleware.ts:82).
- **Description / root cause / evidence:** These paths have no application deadline for a request that stays pending, and retry waits are not cancellation-aware. Script loading resolves only on load/error. Checkout awaits it after order setup. The middleware account-state lookup can delay navigation, unlike the separately bounded readiness helper. No real long-running outage was induced; indefinite pending behavior is a code-grounded risk, not a measured field incident.
- **Affected environments:** Weak/mobile networks, blackholed connections, provider disruption and background/resume.
- **Recommended solution:** Introduce shared abort/deadline support with operation-specific budgets and cancellation-aware backoff. Preserve payment idempotency and reconcile unknown outcomes before retries; an expired UI deadline does not mean an order/payment did not happen. Deduplicate script loading and expose recoverable failure.
- **Complexity / regression risk:** Medium–Large / High around payment reconciliation.
- **Validation:** Hold reads, auth refresh and SDK requests pending; suspend/resume, navigate away, recover connectivity; verify bounded feedback, no leaked pending state and exactly-once business outcomes under approved sandbox tests.

#### R02 — Physical keyboard, text zoom and safe-area behavior are not established

- **Severity / confidence:** Medium / Medium.
- **Files and lines:** [input.tsx:12](../../frontend/src/components/ui/input.tsx:12); [header.tsx:238](../../frontend/src/components/header.tsx:238); [bag/page.tsx:642](../../frontend/src/app/bag/page.tsx:642), additional inputs through 747; [cookie-consent-banner.tsx:41](../../frontend/src/components/cookie-consent-banner.tsx:41); [mobile-bottom-bar.tsx:36](../../frontend/src/components/mobile-bottom-bar.tsx:36), 38–41; [bag-mobile-checkout-bar.tsx:26](../../frontend/src/domains/bag/components/bag-mobile-checkout-bar.tsx:26).
- **Description / root cause / evidence:** Shared/search/address inputs use 14px text; fixed search, utility, checkout and cookie layers use different offsets. The cookie layer’s fixed 5.5rem does not follow the utility bar’s safe-area calculation. Desktop fixtures compute the small input text but cannot establish iOS focus zoom, keyboard occlusion or toolbar behavior. Actual response metadata uses `width=device-width, initial-scale=1` without viewport-fit cover; that omission is **not by itself a defect**, and safe-area values may remain zero. Keyboard resizing can affect the visual viewport differently from layout; see [Chrome’s viewport explanation](https://developer.chrome.com/blog/viewport-resize-behavior).
- **Affected environments:** iOS/Android phones and tablets, notches, landscape, large OS text and onscreen keyboards.
- **Recommended solution:** Validate first. If reproduced, scope readable input sizing and viewport-aware overlay behavior to affected controls. Centralize fixed-stack offsets using measured heights/safe-area. Do not disable user zoom or blindly add viewport-fit cover/global viewport JavaScript.
- **Complexity / regression risk:** Medium / Medium.
- **Validation:** Real search/address/support/coupon input focus, autocomplete, native pickers, keyboard dismissal, rotation, pinch zoom and Safari toolbar expansion; inspect visible viewport and focus position. Ensure submit/close controls remain reachable.

#### R03 — Custom edge navigation and global elastic scrolling may compete with native gestures

- **Severity / confidence:** Medium / Medium.
- **Files and lines:** [edge-swipe-back.tsx:13](../../frontend/src/components/edge-swipe-back.tsx:13), history fallback 13–20, tracking 35–41, gesture 48–63; [mobile-elastic-overscroll.tsx:175](../../frontend/src/components/mobile-elastic-overscroll.tsx:175), top animation and listeners 225–229; [globals.css:175](../../frontend/src/app/globals.css:175), 195–207; [use-lock-body-scroll.ts:5](../../frontend/src/hooks/use-lock-body-scroll.ts:5).
- **Description / root cause / evidence:** A right-edge leftward swipe invokes router.back globally, while browser/OS edge navigation has platform behavior of its own. The fallback history heuristic depends on history length increasing. Global nonpassive gesture listeners and `top` animation also warrant low-end input profiling. Body overflow locking alone has not been proven on physical iOS. Double navigation, jank and scroll-lock leakage were not reproduced on a real device.
- **Affected environments:** Native iOS/Android gestures, hybrid touch laptops, nested scrollers, bfcache/history and low-end devices.
- **Recommended solution:** Retain custom behavior only where its need is demonstrated and it does not conflict with native navigation. Make gesture ownership/cancellation explicit; prefer platform navigation where appropriate. Profile before replacing layout animation or adding device detection.
- **Complexity / regression risk:** Medium / Medium–High because navigation and scroll restoration are global.
- **Validation:** Physical left/right edge gestures, native back/forward, route replacement, external entry, back-then-new-navigation, modal/keyboard open, horizontal gallery/table scroll, multi-touch and dropped-frame recording.

#### R04 — Cart operation locks do not serialize conflicting actions on the same line

- **Severity / confidence:** Medium / Medium.
- **Files and lines:** [use-storefront-cart.ts:127](../../frontend/src/domains/storefront/hooks/use-storefront-cart.ts:127), decrement 127–170, increment 173–201, remove 204–228.
- **Description / root cause / evidence:** Lock keys distinguish `inc:id`, `dec:id` and `rm:id`; opposite actions can therefore overlap and calculate quantities from the same current cart snapshot. Each returned full cart replaces local state without request ordering. The analogous stale wishlist rollback was reproduced in D14, but this cart/backend race was not executed and is not labeled a confirmed quantity defect.
- **Affected environments:** Rapid opposite taps, concurrent line operations and delayed/reordered network responses.
- **Recommended solution:** Test actual backend semantics, then serialize conflicting line operations or reconcile versioned authoritative cart snapshots. Preserve existing duplicate-add protection and stock/server validation. Do not simply discard responses if that loses changes to another line.
- **Complexity / regression risk:** Medium / Medium–High due to cart correctness.
- **Validation:** Controlled inc/dec/remove ordering across one and two lines; delayed failures, stock changes and reload. Compare displayed quantity, subtotal and persisted backend state before permitting checkout.

### Optional improvement

#### O01 — Inactive implementations increase audit and maintenance ambiguity

- **Severity / confidence:** Low / High for the inspected import graph; confirm external consumers before removal.
- **Files and lines:** [checkout/address/page.tsx:3](../../frontend/src/app/checkout/address/page.tsx:3), redirect; [checkout-address-views.tsx:50](../../frontend/src/domains/checkout/address/components/checkout-address-views.tsx:50), 62, 121 and 185; [cart-drawer.tsx:24](../../frontend/src/components/cart-drawer.tsx:24); [quick-view-modal.tsx:165](../../frontend/src/components/quick-view-modal.tsx:165).
- **Description / root cause / evidence:** Older checkout/drawer/quick-view implementations remain while active paths use bag/PDP flows. Different dialog/form styles can mislead future fixes toward unused components. Their existence is not proof that their CSS or large data dependencies ship to users.
- **Affected environments:** Developer maintenance and future changes; no current user-visible failure established.
- **Recommended solution:** Document active owners/entry points first. Remove or archive truly unused code only as a separate, approved cleanup after import/build/test verification. Consolidate duplicated active behavior only when a concrete defect warrants it.
- **Complexity / regression risk:** Small–Medium / Low if isolated; higher if hidden imports exist.
- **Validation:** Search imports/dynamic references, compile, run route and component tests and compare production bundles. This is not a release-blocking redesign task.

## Systemic causes and centralized remediation opportunities

| Shared cause | Findings | Smallest useful central intervention | Preserve/check |
|---|---|---|---|
| Styling utility composition changes intended computed CSS | D01, D13 | Correct typography merge ordering and invalid color token | Existing intended fonts, leading, palette and caller overrides |
| Overlay primitives lack one complete sizing/focus contract | D02–D04, R02 | Bounded dialog body; explicit sheet/sidebar lifecycle, focus and scroll ownership | Existing dialog sizes, animation appearance and desktop nav |
| Multiple independent assumptions about viewport/header/utility heights | D08, R02 | One measured storefront-header property; shared fixed-stack offsets where used | Admin header independence, safe-area defaults and zoom |
| Browser APIs treated as always available | D05, C02, C01 | Guarded storage, recoverable initialization, semantic fetch error policy | Session continuity, conservative consent, idempotency |
| Decorative/global effects outlive their triggering state | D06, D07, R03 | Guaranteed cleanup/cancellation and release-based gesture state | Existing transition identity and navigation semantics |
| Async state updates lack ordering | D14, R04, R01 | Per-resource mutation coordination and authoritative reconciliation | Business state and server contracts |
| Media policy optimized for visual output rather than device delivery | D10, D11, D09 | Shared image policy; responsive video assets/loading and preference handling | Approved image/video color, crop and quality |
| Verification does not exercise the production boundaries it assumes | D15–D17, C03, C04 | Deterministic production test environment, three engines, useful artifacts and patch checks | Production security/readiness behavior |

The desktop-first history explains why intermediate widths, short heights and overlay stacks deserve attention, but it is not itself a defect. Central improvements should be followed by targeted consumer corrections only where measurements still fail. Avoid changing every `vh` to `dvh`, every fixed size to a fluid size, every desktop breakpoint, or every remote image flag without checking its purpose.

## Prioritized remediation plan for approval

| Phase | Work | Completion evidence / dependency |
|---|---|---|
| **0 — Restore trustworthy verification and address runtime patches** | C03 development bootstrap investigation; D15 production test readiness; C04 compatible patch review; preserve current screenshots and test-data baseline. Reproduce D17 on normal Linux checkout. | A known production build can be served and hydrates; critical commerce setup reaches the actual catalog; package review records applicable fixes. No production guard weakening. |
| **1 — Fix shared release blockers** | D01 typography/hero; D02 dialogs; D03 admin nav; D05 storage; D06 route overlay cleanup; D07 refresh lifecycle. Include C02 initialization cleanup. | Focus, reachability and fault regressions pass in all engines; approved visuals remain consistent. Implement in small independently reviewable changes. |
| **2 — Stabilize navigation and async behavior** | D04 sheet lifecycle, D08 offsets, C01 retry classifier, D14 wishlist ordering, D12 dates, D13 token. Validate R01/R04 and implement only the demonstrated recovery/order fixes. | Slow/error/reordered-request scenarios converge to correct state; no duplicate business operations; sticky/header and breakpoint tests pass. |
| **3 — Harden media and device usability** | D10 video delivery, D11 image policy, D09 reduced motion. Run physical tests for R02/R03, then targeted fixes where reproduced. | Measured transfer/decoder improvement with accepted visual quality; physical keyboard, safe-area and gesture journeys pass. |
| **4 — Establish release gates** | D16 cross-engine/visual tests, D17 realistic budgets; production CSP/auth/payment/image validation; device matrix and acceptance review. O01 is optional afterward. | CI artifacts, production smoke results, physical-device sign-off and known residual risks documented. |

Phases 1–3 can overlap where changes are independent, but shared primitive changes should be visually validated before mass consumer edits. Exact effort estimates require agreement on supported devices and access to sandbox accounts/providers. None of this plan has been implemented in existing application source.

## Cross-browser and cross-device validation strategy

### Support baseline

Adopt an explicit support policy before calling the result “cross-browser.” Current Tailwind v4 documentation establishes Chrome 111+, Safari 16.4+ and Firefox 128+ as its foundation. This is stricter than Next’s Firefox baseline; use the stricter requirement for the combined stack. These are framework compatibility floors, not a promise of good performance on every device. See [Tailwind browser support](https://tailwindcss.com/docs/compatibility#browser-support) and [Next installation/browser requirements](https://nextjs.org/docs/app/getting-started/installation).

Recommend current and previous major desktop browsers plus a deliberate oldest-supported baseline check. Actual usage analytics may justify a narrower supported policy; no audience distribution was available for this audit. Test supported older versions through an appropriate browser/device service or preserved environment, rather than claiming latest Playwright proves them.

| Layer | Required coverage | Why |
|---|---|---|
| Windows desktop | Chrome/Edge Chromium, Firefox; 1024, 1280, 1536 and wide viewport | Current layout breakpoints, keyboard, zoom, scrollbar behavior |
| macOS desktop | Actual Safari plus Chrome/Firefox smoke | Native WebKit/fonts/input/media behavior not represented by Windows WebKit |
| iPhone | Small screen and a notched current device; actual Safari, supported older iOS if promised | Keyboard, toolbar, safe areas, touch, autoplay, app switching and payment redirects |
| Android | Low/mid-range physical phone and current mainstream device; Chrome; Samsung Internet if supported audience warrants | CPU/memory/network constraints, native back, font scaling, keyboard and uploads |
| Tablet/hybrid | iPad portrait/landscape, Android tablet or touch laptop as relevant | 768/1024 transitions, touch plus pointer, rotation while overlays are open |
| Automated engines | Chromium, Firefox, WebKit; desktop and touch-enabled configurations where supported | Repeatable regression coverage; never substituted for physical sign-off |

Test 320, 360, 390/393, 430, 768, 820, 1024, 1280, 1536 and 1920 CSS widths, with special attention to one pixel below/at/above 640, 768, 1024, 1280 and 1536 where used. Include 844 × 390 and similarly short landscape heights, not just portrait phones. Add continuous resizing to detect content-dependent gaps between fixed snapshots. Test 200% text, desktop 200% and 400% zoom, and long words/content. Reflow assessment should follow [WCAG’s 320 CSS-pixel guidance and two-dimensional-content exceptions](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html), rather than banning all table scrolling.

### Required journeys and states

1. Cold home load: fonts, hero actions, announcement, cookie notice, video fallback and scroll to every section. Repeat with slow/failed image/font/media responses.
2. Header/menu/search: nested submenus, empty/long queries, keyboard navigation, overlay close/return focus, rotation/resizing while open, no hidden-page scroll or focus leakage.
3. Product discovery: filters/sort, empty/error/loading lists, long product names and prices, wishlist toggling, PDP variants/stock/quantity, gallery scrolling, sticky panels and unavailable products.
4. Navigation lifecycle: direct deep links, client route transitions, back/forward, bfcache, canceled route load, tab suspension/resume, denied storage and reduced motion.
5. Bag/address: empty and populated states, opposing quantity operations, removal, coupon errors, many saved addresses, long address text, add/edit validation, keyboard/autofill and all fixed utility layers together.
6. Payment sandbox: authenticated and guest transitions where supported, SDK failure, provider dismissal/failure/success, duplicate taps, return from external app, 401 refresh, uncertain response and reconciliation. Confirm orders/payments exactly once. Do not use live money for regression tests.
7. Profile: long order history, status changes, cancellation/exchange dialogs, address/support forms, expired session, sign-out/in and different accounts.
8. Admin: every navigation destination, large tables with independent horizontal scroll, pagination/filtering, long identifiers, create/edit dialogs, native date and file pickers, image preview/upload failures, role expiry and unauthorized routes. Use approved seeded data; do not mutate production records to test responsiveness.
9. Accessibility usability: keyboard-only, visible focus, dialog names/roles, VoiceOver on iOS/macOS, TalkBack on Android and desktop screen-reader smoke. Verify target sizes/spacing, contrast and focus not obscured on key controls; use automated checks as support, not certification.

Use realistic cold/warm caches, approximately slow 4G and high-latency/loss conditions, offline before and during operations, CPU throttling plus actual low-end hardware, reduced motion, available reduced-data preferences, blocked storage, and timezone variations. Chromium throttling results are not assumed to reproduce identically in other engines; physical network shaping is useful for comparable tests. Capture screenshots/video, console, failed requests, response headers, timing and exact OS/browser/device settings for every discrepancy.

For desktop-versus-phone discrepancies, compare **the same build and HTTPS URL first**. Record origin trust, viewport/visualViewport, DPR, text scaling, font readiness, safe-area insets, pointer/hover capability, media-query results, keyboard/toolbar state, content and auth state. The tests here already show one origin-trust discrepancy (C02); do not assume all remaining discrepancies are CSS.

## Automated regression strategy for CI/CD

Build on Vitest and Playwright already installed. A new application dependency or test framework is unnecessary. An accessibility testing helper can be evaluated as a development-only addition if the existing suite cannot provide the desired checks.

### Per pull request

- Pin Node/package lock/browser versions and run lint, existing Vitest, TypeScript through the production build, applicable security checks and deterministic readiness setup. Align local verification with CI Node rather than mixing build artifacts across environments.
- Run three-engine smoke tests covering hydration, navigation/search/login, hero/PDP, bag/address primitives, admin sidebar and failure cleanup. Use fixtures for isolated CSS/fault regression and a separate real production server for Next integration.
- Add focused tests tied to findings: computed heading leading plus CTA clipping; bounded scrollable dialogs; closed sidebar excluded from focus; no stale overlay after storage/route failure; no refresh before release; engine-independent safe retries; stale wishlist rollback; local datetime conversion; checkout initialization cleanup.
- Add geometric assertions beyond `isVisible`: bounds within intended clip/viewport, action hit-testing/clickability, reachable scroll regions, no unintended horizontal document overflow, and no focus under sticky layers. Allow intentional table/carousel overflow locally.
- Establish reviewed visual snapshots by browser/OS at representative widths. Wait for fonts and deterministic data, control time/media/animation, and mask only truly nondeterministic content. Review intentional changes individually; never bulk-accept failures. Use sensible image tolerances for rendering differences rather than demanding cross-engine pixel identity.
- Fail on unexpected page errors, hydration warnings, relevant CSP violations and unexpected application request failures; use a narrow documented allowlist. Keep console assertions independent of pageerror because the observed dev failure produced console evidence without a useful pageerror.
- Retain traces, screenshots, console and network summaries on failure; avoid retry settings that conceal flakes. Attach the build identifier and browser versions to results.

### Nightly / release candidate

- Broaden the viewport/state matrix, long data, zoom/reflow, storage and network fault injection, timezone and request ordering tests. Exercise actual backend test services and seeded authorization states.
- Run production auth/payment sandbox integrations separately from mocked tests. Test CSP with the actual deployment domains, uploads, image optimizer and redirects.
- Measure cold/warm route transfer and lab performance on a fixed runner; trend results and investigate regressions. Keep actual field/RUM monitoring separate from synthetic scores and aligned with the site’s consent/privacy policy.
- Schedule physical-device/manual checks for release candidates and after shared overlay/gesture/header/media changes. Hosted real-device automation may help, but human keyboard/gesture and visual-quality checks remain necessary.

### Test architecture boundaries

Mock browser APIs to test client recovery, but do not use browser request interception to pretend server readiness/auth middleware has been satisfied. Use deterministic local server-side dependencies for that boundary. Seed a separate test database for business-state assertions; reset per test or worker. Never reuse an arbitrary development process for a release gate. Avoid asserting exact timestamps/animation frames when the requirement is reachability or eventual state. Use the existing hooks/primitives as test targets; tests should verify user outcomes rather than mirror implementation details.

## Production-readiness acceptance criteria

Release sign-off should require all of the following, with recorded evidence:

1. **Defects:** No unresolved Critical or High finding in the supported production paths. Any lower-priority exception has an owner, explicit impact/scope and follow-up date. The High potential timeout risk is either disproved by bounded behavior or remediated and tested.
2. **Build/runtime:** Clean pinned CI install, lint/unit/build pass, intended budget checks pass with justified definitions, production server hydrates and all critical journeys pass. No unexplained hydration, uncaught runtime or relevant CSP errors. Readiness failures show the intended recovery page rather than masquerading as a test pass.
3. **Layout:** At supported widths/heights and zoom/text settings, essential content/actions are reachable, no unintended document-level horizontal scrolling occurs, and hero/dialog/nav clipping is eliminated. Intended table/gallery scrolling is preserved. Header/utility layers do not cover focused fields or actions.
4. **Design preservation:** Approved before/after comparisons preserve brand colors, fonts, intended leading/proportions, imagery/crops, spacing hierarchy and user journeys. Fixes to unintended clipping/invalid computed styles are documented rather than normalized into a redesign.
5. **Keyboard/accessibility:** Dialogs/sheets have correct focus entry, containment, Escape and restoration; hidden navigation is not focusable; all key controls are keyboard and touch operable; reduced-motion and pause behavior work. Physical screen-reader smoke passes for commerce/navigation.
6. **Resilience:** Denied storage, offline/stalled requests, stale responses, failed routes/media/SDK, auth expiry and background/resume leave a usable recoverable UI. Decorative overlays and global listeners clean up. Cart/wishlist converge to authoritative state; payment/order retries retain idempotency and reconcile uncertain outcomes.
7. **Device validation:** Actual iOS Safari and Android Chrome runs pass the agreed matrix, including keyboard, orientation, safe area, native gestures, autofill/file picker and payment return. macOS Safari passes the desktop WebKit check. Emulator-only results are explicitly insufficient for this criterion.
8. **Performance:** Establish and pass route-specific transfer/media budgets on the production build and target low-end device/network profile. No unnecessary offscreen autoplay/download work; responsive product images are verified from actual network responses. Target field p75 **LCP ≤2.5s, INP ≤200ms, CLS ≤0.1**, segmented mobile/desktop, consistent with [Core Web Vitals guidance](https://web.dev/articles/vitals). If field data is not yet sufficient, use documented lab budgets as provisional release evidence and monitor after launch; do not claim a field pass from Lighthouse alone.
9. **Compatibility/security:** Support floors are documented, applicable dependency advisories are patched or explicitly assessed, production CSP remains appropriately restrictive, and auth/payment/upload/image flows pass with deployed origins. No generic device/UA hack is accepted without a reproducible need and regression coverage.
10. **Operations:** CI keeps actionable failure artifacts; release monitoring distinguishes browser/network/route failures without exposing sensitive data; a rollback plan and post-release smoke checklist exist. No test publishes content, sends real payments or mutates production customer/admin data unintentionally.

## Evidence index and reproduction notes

All paths below are under `.audit/frontend-2026-12-13/`. These are audit artifacts, not application changes.

| Artifact | Contents |
|---|---|
| [verification-summary.json](verification-summary.json) | Hash preservation, engine versions, fixture case count and route count |
| [source-inventory.json](source-inventory.json) | Complete source inventory, imports, flags, line counts and SHA-256 baseline |
| [route-sweep-results.json](route-sweep-results.json) | 43 read-only route results and response metadata |
| [fixture-results.json](fixture-results.json) | Three-engine layout/interaction measurements across five viewports |
| [advanced-results.json](advanced-results.json) | Storage, network retry, checkout origin, focus, dialog and heading probes |
| [failure-results.json](failure-results.json) | Opaque transition leak, held pull refresh, invalid color, timezone and sticky overlap |
| [race-results.json](race-results.json) | Wishlist stale-response rollback in three engines |
| [probe-results.json](probe-results.json) | Existing development-server observations and console evidence |
| [catalog-image-sample.json](catalog-image-sample.json) | Public catalog image HTTP metadata sample |
| [media-metadata.json](media-metadata.json) | ffprobe sizes, codec, bitrate, resolution and frame rate for active videos |
| [npm-audit.json](npm-audit.json) | Dependency advisory details at audit time |
| [build-retry.log](build-retry.log), [build.log](build.log) | Isolated build results, including initial failure |
| [budget-results.log](budget-results.log) | Performance budget checks against isolated build |
| [e2e.log](e2e.log), `e2e-results/` | Failed existing commerce run, traces and screenshots |
| `fixture-*.png`, `confirmed-*-hero.png` | Browser screenshots supporting geometry findings |
| `fixture.jsx`, `fixture-stubs.jsx`, `fixture-run.cjs`, `advanced.cjs`, `failure-probes.cjs`, `race-probes.cjs` | Audit harness and controlled fault reproductions |

From the repository root, the component probes can be repeated with `node .audit/frontend-2026-12-13/fixture-run.cjs`, `advanced.cjs`, `failure-probes.cjs` and `race-probes.cjs` using their full paths. They require the saved build CSS/fonts, local dependencies and installed Playwright browsers. The harness is an audit aid, not a substitute for checked-in production E2E. The build snapshot contains junctions to application dependencies/public assets: do not recursively delete or move its directory with tooling that follows junction targets.

Existing `frontend/.telemetry/client-events.ndjson` was already modified at the start and was left intact; interacting with the running development app can append telemetry. Final source hash verification found no changes to the 364 inventoried source files. The new `.audit/` directory contains the report and supporting evidence. No remediation, dependency upgrade or existing-source modification was performed.
