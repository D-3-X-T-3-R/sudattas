# Sudatta's Design System

Rules to follow before creating or editing UI. If `design-system/pages/<page>.md` exists, its rules override this file for that page.

- **Token values:** `src/styles/tokens.css`
- **Shared components:** `src/components/ui/`
- **How the current UI looks in detail** (logo, navigation, type sizes): `DESIGN.md`

Generated with ui-ux-pro-max (e-commerce, luxury), then adapted to the Sudatta's brand. The generated palette, Inter font and "Liquid Glass" style were rejected because they do not match the brand.

## 1. Colors

The brand colors are **green and gold**, on an ivory background. Maroon is the only red and is not a brand color.

| Color | Hex | Token | Use |
|---|---|---|---|
| Green (brand) | `#184A39` | `--color-green` | Primary buttons, header, prices, headings |
| Gold (brand) | `#C6AA62` | `--color-gold` | Gold buttons, dividers, borders, icons |
| Ivory | `#F6F3EA` | `--color-bg-ivory` | Page background |
| Maroon | `#7A1F2B` | `--color-error` | Errors, invalid fields, destructive actions |
| Heart red | `#B3261E` | `--color-heart` | Saved wishlist hearts only |

Every other color is a supporting neutral or a shade of these four, and already has a token: `--color-surface`, `--color-line`, `--color-ink`, `--color-muted`, `--color-green-2` (green hover), `--color-gold-soft` (gold hover), `--color-gold-text` (gold text on light backgrounds).

- Never write a hex value in a component. Use a token. Exceptions: the metallic logo, the Google sign-in logo, fallback values, and chart colors, which live in `src/lib/chart-colors.ts`.
- Do not add another red or a new brand color. If a shade is missing, add it to `tokens.css` first.

### Contrast (normal text needs 4.5:1)

| Text on background | Ratio | Allowed for normal text |
|---|---|---|
| Green on ivory | 9.1 | Yes |
| White on green | 10.1 | Yes |
| Charcoal (`--color-ink`) on gold | 6.3 | Yes |
| Muted on ivory | 5.4 | Yes |
| `--color-gold-text` on ivory | 5.6 | Yes |
| Gold on green | 4.49 | No. Use `--color-gold-on-green` |
| Gold on ivory | 2.0 | No. Decoration only |
| Maroon on ivory | 9.2 | Yes |
| White on maroon | 10.2 | Yes |
| Maroon on green | 1.0 | Never. Use `--color-error-on-deep` (soft gold) |

Maroon is quieter than a bright red, so never rely on color alone for errors. Always write a clear message and use `role="alert"`.

## 2. Buttons

Always use `Button` from `@/components/ui/button`. For links that look like buttons, use `<Button asChild><Link href="...">...</Link></Button>`.

Shape, height, padding and text size are **the same on desktop and mobile**.

| Size | Min height | Side padding | Text | Use |
|---|---|---|---|---|
| `default` | 44px | 20px | 13px | Most actions |
| `sm` | 44px | 12px | 12px | Actions inside cards and toolbars |
| `lg` | 48px | 24px | 13px | Main action of a page or section |
| `icon` | 44 × 44px | none | none | Icon only; needs an `aria-label` |

Corners are always 6px (`--radius-control`). No pill-shaped action buttons.

| Variant | Use |
|---|---|
| `default` (green) | The main action. One per section |
| `gold` | Main action on green or photo backgrounds, and in quick view and the cart drawer |
| `outline` | Secondary actions |
| `ghost` | Low-emphasis actions |

- For Remove, Delete and Cancel order, use `variant="outline"` with `data-destructive={true}`.
- Pass only layout classes to `Button` (`mt-4`, `w-full`, `flex-1`). Never pass `rounded-*` or `h-*`: `button-shape.test.ts` fails if you do. Also avoid padding, text size and tracking classes.
- Width may change by screen size (`w-full lg:w-auto`). Shape and height may not.
- Let long labels wrap with `whitespace-normal`.

**Not action buttons**, so they may stay as a raw `<button>`: header and menu links, navigation tabs and dock, segmented toggles, product and category cards, image thumbnails and the small controls on them, size chips, the joined quantity stepper, carousel dots, star ratings, sortable table headings, search result rows, and text links.

**Product photos:** the mobile product page uses the coverflow in `src/components/product-coverflow.tsx` (25° tilt, side photos at 90% size, gold-dark active dot). Photos are never cropped, the side photos loop, and the tilt is off for reduced motion. Desktop keeps one framed photo with thumbnails.

**Pages with their own bottom action (mobile):** product pages, and the bag while it has items, hide the bottom bar. An empty bag keeps it. The rule is `hasBottomAction` in `src/components/site-header.tsx`. On these pages the header carries menu and search on the left, wishlist and bag with item counts on the right. The logo stays centred, as on every other mobile page. Profile or Sign In is in the menu. The page's own bar sits at the bottom edge with safe-area padding.

**Bag page:** items come first, in one card with a line between them. Delivery, payment, coupon and total follow in one panel: below the items on mobile, beside them on desktop. "Checkout" is the only solid green button. Each fact appears once. Under the product name show fabric and weave if the product has them, never the category. A sold-out message names the size. Size and quantity sit on one row with small "Size" and "Qty" labels above them, the same on every screen. An offer shows its discount, then its conditions, such as "on orders above ₹2,000 · First order only"; loyalty offers say "Thank you for your loyalty". Offers the account cannot use are not listed, and a refused code says why. Coupons work with online payment only: with "Cash on delivery" chosen, `CouponsOnlineOnly` replaces the coupon field, says which code came off, and links back to "Pay online", which restores it. Shipping reads "Free", in green on a light gold tint, only after a real quote of zero; before that it shows a dash, never ₹0.00. Use sentence case, not spaced capitals, for labels here. The mobile bottom bar shows the address and payment choice, and steps aside when the page's own checkout button is on screen.

**Profile page:** four tabs: Profile, Orders, Addresses, Support. The current one has the same soft green pill as the bottom bar (`--color-green` at 10%, fully rounded, sliding): text tabs in a rounded track on phones, an icon and label sidebar on desktop. On phones the page scrolls normally and only the tabs stay, below the site header. "Your Profile" is the only script heading, as on the bag and wishlist; section names are plain 16px headings. Saved addresses use `AddressBlock` from `src/components/address-block.tsx`, shared with the bag. Item names are green links to the product, as in the bag. Signed out, show `EmptyState`. Each section is one card with lines between its parts, and secondary actions are text links (`TextAction`). Orders use one card per order, never one per item, with the timeline folded under "Track order". Don't repeat order, shipping or payment facts in Support.

**Product page facts:** delivery, box contents and exchanges sit in one gold-edged `ProductFactsPanel`. State each fact once; longer policy text goes in the fold-out sections. Leave out details the product doesn't have; never show "N/A".

**After payment:** use `PaymentResult` for every outcome: what happened, one solid button, then "What happens next".

**Wishlist heart:** use `WishlistHeart` from `src/components/ui/wishlist-heart.tsx` in a `ghost` icon button, with no border. Call `popWishlistHeart` when saving, never when removing. Saved is filled with `--color-heart`; unsaved is a charcoal outline. It is 28px beside "Add to bag" and 24px on photos, inside a 44px tap area. On photos pass `onPhoto`: a pale edge keeps it visible without a box.

**Fly to bag / wishlist:** use `flyToIcon` from `src/lib/fly-to-icon.ts`. Call it for the bag only after the add succeeds. Mark new bag or wishlist icons with `data-fly-target`. It is off for reduced motion. Bag and wishlist changes show no success message; only customers with reduced motion see one. Errors always show a message, and screen readers always hear the change.

## 3. Forms

- Use `Input`, `NativeSelect`, `Select`, `Textarea` and `PhoneNumberInput`. Never write a raw `<select>` or `<textarea>`. Fields are 44px high with the same 6px corners as buttons. Raw `<input>` is only for radios, sliders, file pickers and hidden fields.
- Everywhere, use `Checkbox` to pick several options from a list, and `Switch` or `SwitchRow` for a single yes/no. Never use chips for these. On is green with a tick that draws in; the animation takes about 0.25s and is off for reduced motion. Rows are at least 44px high and the whole label can be tapped.
- For addresses, always use `AddressForm` from `@/components/address-form`. The bag and profile share it.
- Every field has a visible `<label>`: `mb-1 block text-xs text-[var(--color-muted)]`. A placeholder is not a label.
- Show errors below the field. Mark only the fields that are wrong with `aria-invalid`.
- Add `autoComplete` to name, phone and address fields.
- Keep field text at 16px on touch screens so iOS does not zoom in. `globals.css` does this for text fields.

## 4. Spacing, corners and shadows

| Token | Size | Use |
|---|---|---|
| `--space-xs` | 4px | Label to field |
| `--space-sm` | 8px | Between buttons, icon to text |
| `--space-md` | 16px | Card padding on mobile, page gutter |
| `--space-lg` | 24px | Card padding on desktop, between groups |
| `--space-xl` | 32px | Between blocks |
| `--space-2xl` | 48px | Between sections on mobile |
| `--space-3xl` | 64px | Between sections on desktop |

These match Tailwind's scale, so `gap-2` equals `--space-sm` and `p-4` equals `--space-md`. Do not use one-off values such as `p-[13px]`.

- Cards and dialogs use `--radius-panel` (8px).
- Use only `--shadow-subtle`, `--shadow-soft`, `--shadow-action` and `--shadow-lift`.

## 5. Typography

- **Allura:** section headings. **Playfair Display:** homepage hero and display text. **Montserrat:** everything else.
- Use `HeroHeading`, `SectionHeading` and `Kicker` from `@/components/ui/typography`.
- **Hierarchy, largest to smallest:** (1) one page title per page: `SectionHeading as="h1"`, or the product name on product pages. Messages after payment use Playfair instead, because script is hard to read in a sentence that matters. (2) Section headings: Playfair 20px, 24px on desktop, on reading pages (About, policies); Montserrat 16px semibold inside cards and panels. (3) Labels in a card: 14px semibold. (4) Body 14-16px, muted. 12px capitals are only for a kicker above a title, never for a heading. No section heading is larger than the page title.
- Text is at least 12px (`text-xs`). The "New" and "Out of stock" photo ribbons are the only exception.

## 6. Layout

- The layout switches from mobile to desktop at 1024px (`lg:`).
- Use `PageShell`, `Section` and `Card`. Do not set full-screen heights in page files.
- Fixed bottom bars must not cover content and must allow for `env(safe-area-inset-bottom)`.

## 7. Interaction

- Keep focus outlines visible. Never remove one without a replacement.
- Transitions take 150–300ms, and must not move surrounding content.
- Respect `prefers-reduced-motion`.
- Use Lucide icons, not emoji.
- Never show state by color alone. Add text, an icon, or `aria-pressed`.

## 8. Admin panel

The admin uses the same colors, buttons, fields and fonts as the storefront. Only the layout differs.

- **Navigation:** green sidebar from 1024px. Below that, a floating bottom bar with Home, Orders, Products, Payments and More. "More" opens the full menu. Both read from `src/lib/admin-nav-groups.ts`.
- **Page title:** one display heading per page, with at most one main button beside it (`AdminPageShell action`).
- **Tabs:** `AdminTabStrip`, a rounded bar with a soft green pill. On phones every tab fits without swiping: the bar is full width, two-word labels may use two lines, and four or more tabs use 12px text. Keep labels to one or two short words and at most five tabs.
- **Tables:** add the `admin-table` class and give every `td` a `data-label` (about 14 characters or fewer) or `data-actions`. Below 768px each row becomes a labelled card.
- **Status:** use `StatusBadge`. Green is done, gold needs action, neutral is in progress, maroon failed or was cancelled.
- **Delete in a row:** a maroon icon with no box. Filled maroon buttons are only for actions with words.
- **Step-by-step forms:** "Next" checks only the current step, "Back" keeps what was typed, and the final action appears on the last step only. Editing an existing item keeps "Update" on every step.
- **Pinned bars:** sit above `var(--admin-dock)` so the bottom bar never covers them.
- **Charts:** colors come from `src/lib/chart-colors.ts`. The category order was checked for color blindness, so keep the order and always show labels.

## Checklist before finishing

- [ ] Checked at 390px, 768px, 1024px and 1440px
- [ ] No overlaps, clipped text or sideways scrolling
- [ ] Only shared components and tokens; no hex values
- [ ] Buttons have the same shape and height on desktop and mobile
- [ ] Everything works by keyboard, with visible focus
- [ ] Loading, empty, error and disabled states look right
- [ ] Typecheck, lint and tests pass
