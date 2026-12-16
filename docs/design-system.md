# Design system

The visual language for the web app (and later the Flutter apps). The source of
truth is the token files in [`design/tokens/`](../design/tokens/), written in the
[Design Tokens Format Module 2025.10](https://www.designtokens.org/tr/2025.10/)
(W3C Community Group, stable). CSS variables for the web and Dart constants for
Flutter are generated from them; never hard-code a colour or size in a component.

| File | Contents |
| --- | --- |
| `base.tokens.json` | Fonts, type sizes, radii, spacing, touch target |
| `dark.tokens.json` | Colours for dark mode (the default look) |
| `light.tokens.json` | Colours for light mode |

The app follows the device setting (`prefers-color-scheme`); both modes are
first-class.

## Character

Precise like a tool, calm until something needs you. A cool blue-grey graphite
ground, one warm accent (amber) for the brand, big tabular numbers.

## Colour roles

| Token | Use |
| --- | --- |
| `background` | App ground |
| `surface` | Cards, sheets, inputs |
| `border` | Hairlines and outlines |
| `foreground` / `muted` | Primary and secondary text |
| `brand` | Amber: FAB, active tab, key figures, brand marks |
| `primary` / `on-primary` | Primary buttons and FAB: amber fill with dark text in both modes |
| `track` | Empty part of gauges and progress bars |
| `status.{ok,soon,due}.{fg,bg,border}` | Wear and maintenance status |

In light mode amber is used only as a fill (with dark text, 9.3:1) or for
icons and outlines in the darker `brand` shade. Amber text on a light ground
fails contrast.

**Amber is never a status.** Status uses its own colours, so a status chip can
never be mistaken for a button.

## Status

Every status shows **icon + label + shape**, so it reads without colour
(colour-blind users, greyscale, bright sunlight):

| Status | Look | Icon | Meaning |
| --- | --- | --- | --- |
| OK | blue, solid outline, tinted fill | check | Fine |
| Soon | coral, **dashed** outline | clock | Attention soon, e.g. ≥ 80 % of a limit |
| Due | coral, **solid fill** | warning triangle | Due or over the limit |

Soon and Due share one hue on purpose: one colour means "deal with this", and
the fill says how urgent it is.

## Typography

- **Inter** for headings (800) and body (400 to 600).
- **JetBrains Mono** for every number with a unit (km, h, %, mm), dates in
  lists and small uppercase section labels. Numbers use tabular figures so
  columns line up.
- Key figures (distance on a part) are large (`font.size.figure`).

## Shape and density

- Radius `md` (8 px) for cards, buttons and inputs; status chips are pills.
- Mobile: airy cards, one action per row, touch targets ≥ 44 px.
- Desktop: denser tables for the part tree; same tokens.

## Components

The web app uses [shadcn-svelte](https://shadcn-svelte.com) (Bits UI +
Tailwind). Its CSS variables are filled from the tokens:

| shadcn-svelte variable | Token |
| --- | --- |
| `--background` | `color.background` |
| `--foreground` | `color.foreground` |
| `--card`, `--popover` | `color.surface` |
| `--card-foreground`, `--popover-foreground` | `color.foreground` |
| `--primary` / `--primary-foreground` | `color.primary` / `color.on-primary` |
| `--secondary` | `color.surface` |
| `--muted` / `--muted-foreground` | `color.surface` / `color.muted` |
| `--border`, `--input` | `color.border` |
| `--ring` | `color.brand` |
| `--destructive` | `color.status.due.bg` |
| `--radius` | `radius.md` |

Status chips, the wear gauge and the brand colour are our own additions
(`--status-*`, `--brand`, `--track`).

## Accessibility

Target WCAG 2.2 AA. All text pairs in the token files reach at least 4.5:1
(checked: lowest is light-mode `brand` on `background` at 5.1:1). Icons:
[Lucide](https://lucide.dev); custom part icons (chain, cassette, wheel, …)
follow its 24 px grid and stroke width.
