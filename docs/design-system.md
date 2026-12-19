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
| `selected` | Selected row, active nav item, pressed surface |
| `border` | Hairlines and card outlines |
| `border-strong` | Input outlines, switch track when off, dashed placeholders |
| `foreground` / `muted` | Primary and secondary text |
| `brand` | Amber: FAB, active tab, key figures, brand marks |
| `primary` / `on-primary` | Primary buttons and FAB: amber fill with dark text in both modes |
| `track` / `gauge` | Empty and filled part of gauges and progress bars |
| `scrim` | Backdrop behind sheets and dialogs |
| `link` | Text links and back links |
| `illustration.*` | Generic bike drawings: frame, wheel, detail, leader (lines, hidden parts) and the ground card behind them |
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

Where status shows up:

- **Chip** (icon + label) next to a title, in tables and on bike cards.
- **Leading icon** in task lists ("Needs attention"): a 36 px circle in the
  status style (Due filled with warning, Soon dashed with clock), no chip in
  the row. Lists are sorted by urgency.
- **Icon-only chip** in dense rows (part tree): the icon keeps an accessible
  label (`role="img"`, `aria-label="OK"`).
- **Group chips** on the part tree: a group (Drivetrain, Rear wheel, …) shows
  the worst status among its parts plus a count of the others that need
  attention ("Tire soon +1"), in the due style as soon as any part is due.
- **Markers on the bike drawing** (bike overview): Due = coral filled pill with
  label, Soon = dashed pill, OK = small blue ring with a check. Wheel markers
  sit on the spokes at hub height. Each marker has a 34 px hit area and an
  accessible label ("Chain: due"); the part tree below the drawing repeats
  everything that needs attention, so nobody has to hit a small marker.

## Typography

- **Inter** for headings (800) and body (400 to 600).
- **JetBrains Mono** for every number with a unit (km, h, %, mm), dates in
  lists and small uppercase section labels. Numbers use tabular figures so
  columns line up.
- Key figures (distance on a part) are large (`font.size.figure`, 40 px).
- Page titles use `font.size.heading` (28 px) on every screen, sheet and panel
  titles `font.size.title` (20 px).

## Shape and density

- Radius `md` (8 px) for cards, buttons, inputs and the drawing card;
  status and filter chips are pills; FAB and bottom sheets use `xl` (16 px).
- Mobile pages start 44 px from the top (below the status bar), with 20 px
  side margins; pages with a back link put it at the same height.
- Grouped lists (settings, forms): `space.6` (24 px) above each group
  header; a sub-label inside a group ("Notify me about") sits closer, at
  `space.3` (12 px), so it reads as part of the group above.
- **Selection**: chips and segmented controls show the selected option as an
  amber fill with dark text; selectable cards (templates, rides to keep) show
  an amber outline. Tabs use an amber underline.
- Mobile: airy cards, one action per row, touch targets ≥ 44 px.
- Desktop: denser rows in the part tree; same tokens.

## Icons and actions

Icons are [Phosphor](https://phosphoricons.com) (`phosphor-svelte` on the
web; Flutter later via `phosphor_flutter`). Weight **regular** by default,
**bold** at 16 px and below so small icons keep their contrast, and **fill**
only for the active tab in the tab bar (More stays bold, as its filled glyph
reads as a block). No other weights (thin, light, duotone).
Sizes: `icon.size.sm` 16 px in chips and small buttons, `md` 20 px in
buttons and rows, `lg` 24 px in the tab bar and FAB.

- **Icon + short label** for most buttons: Service (wrench), Swap
  (arrows-left-right), Mount (plus-circle), Unmount (minus-circle), Import
  (upload-simple), Add part (plus), Save (check), Continue / Send code (arrow after the label).
- **Icon only** for actions everyone knows: close (x), sync, stepper − / +,
  account (user), FAB (plus) and the row menu (dots-three). Icon-only buttons
  always have an `aria-label` and a 44 px target.
- **No quick check buttons on rows.** A due or soon task is never confirmed
  from a list with a bare check icon; the action is labelled where it happens
  (see *Tasks* below).
- **Leading icons** in settings rows and in the desktop navigation; a
  caret-right at the end of rows that open a page.
- Don't overload: one icon per button, no icons on status-free text, tabs
  and segmented controls stay text (theme switch may show monitor/moon/sun).

## Patterns

- **Log service sheet**: bottom sheet over `scrim`; type chips (Wax, Clean,
  Lube, Measure), the due one preselected; optional measurement with a
  stepper; Save as the full-width primary button.
- **Tasks**: tapping a part row opens the part's detail page. Its rule cards
  carry a labelled action for the due or soon task (wrench + "Wax",
  "Top up", …) that opens the service sheet with the right type preselected.
- **Row menu** (dots-three, also on long press or right click): the shortcut
  for rows that would otherwise need a trip to the detail page. Part rows
  offer Log service, Swap part, Unmount and Open part.
- **Bike page**: one header (name, model, km and hours on the right) and
  three tabs: Overview, Log, Rides. The garage opens a bike on Overview;
  desktop uses the same tabs.
  - **Overview** shows the bike drawing with its markers and, directly
    under it, the part tree. Groups (Drivetrain, Rear wheel, Front wheel,
    Brakes, Suspension, Cockpit, Frame) start collapsed; groups with a due or soon part
    start open and move to the top. Tapping a group chip on the drawing
    opens that group and scrolls to it; a chip for a single part opens the
    part.
  - **Log** lists services, mounts and swaps, newest first.
  - **Desktop**: drawing and part tree side by side, the latest Log entries
    below them.
- **Counts on bike cards** say "2 tasks"; the chip shows the worst status.
- **Choosing between items** (e.g. overlapping rides): tap the card to pick
  it, no extra "Keep" buttons; an undo toast ("Kept Morning Gravel · Undo")
  replaces a confirmation dialog.
- **Settings**: switches (`primary` fill when on, `border-strong` track when
  off, disabled at 45 % opacity) for channels and events; segmented controls
  for unit system (Metric / Imperial) and theme (System / Dark / Light, stored
  on the device only).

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
| `--accent` | `color.selected` |
| `--muted` / `--muted-foreground` | `color.surface` / `color.muted` |
| `--border` | `color.border` |
| `--input` | `color.border-strong` |
| `--ring` | `color.brand` |
| `--destructive` | `color.status.due.bg` |
| `--radius` | `radius.md` |

Status chips, the wear gauge, the bike drawing and the brand colour are our
own additions (`--status-*`, `--brand`, `--track`, `--gauge`, `--link`,
`--scrim`, `--illustration-*`).

## Accessibility

Target WCAG 2.2 AA. All text pairs in the token files reach at least 4.5:1
(checked: lowest is light-mode `brand` on `background` at 5.1:1). Input
outlines and the off switch track (`border-strong`) reach at least 3:1 against
`surface` and `background` (non-text contrast). `border` is decorative only;
never use it as the sole outline of a control. Bike drawings are decorative
(`aria-hidden`); the markers on top carry the information. Custom part icons
(chain, cassette, wheel, …) follow Phosphor's grid and the regular weight's line thickness.
