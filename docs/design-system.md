# Design system

The visual language for the web app (and later the Flutter apps). The source of
truth is the token files in [`design/tokens/`](../design/tokens/), written in the
[Design Tokens Format Module 2025.10](https://www.designtokens.org/tr/2025.10/)
(W3C Community Group, stable). CSS variables for the web and Dart constants for
Flutter are generated from them; never hard-code a colour or size in a component.

| File                | Contents                                                |
| ------------------- | ------------------------------------------------------- |
| `base.tokens.json`  | Font, type sizes, radii, spacing, control and row sizes |
| `dark.tokens.json`  | Colours for dark mode                                   |
| `light.tokens.json` | Colours for light mode                                  |
| `../icons/*.svg`    | Our own icons for parts and services                    |

The app follows the device setting (`prefers-color-scheme`); both modes are
first-class.

## Character

Calm until something needs you, and still a workshop tool: a cool graphite
ground, lists cut into segments, and the bike drawing as the centrepiece. Amber
is the only colour that speaks.

1. **Only what needs you gets a mark.** A part that is fine shows its value and
   nothing else: no tick, no "OK".
2. **One amber action per screen.** Everything else is tonal or plain.
3. **Phone and desktop are two layouts.** The phone follows Material 3 (big
   targets, sheets, navigation bar). The desktop is made for a large display and
   a mouse (tables, a detail pane, hover, keys), not a stretched phone.

## Colour roles

| Token                    | Use                                                                      |
| ------------------------ | ------------------------------------------------------------------------ |
| `background`             | App ground                                                               |
| `panel`                  | Navigation bar, side menu, detail pane, sheets, nested rows              |
| `surface`                | List segments, tiles, search fields, hovered table rows                  |
| `raised`                 | Tonal buttons, the track of a choice row, menus                          |
| `selected`               | Current nav item, selected table row                                     |
| `foreground` / `muted`   | Primary and secondary text. `foreground` also fills whatever is selected |
| `border`                 | Decorative hairlines and key caps                                        |
| `border-strong`          | Outlines of inputs, radios and checkboxes                                |
| `primary` / `on-primary` | Amber fill of the one main action                                        |
| `track` / `gauge`        | Empty and filled part of bars                                            |
| `status.soon.fg`         | Amber text and icon for "due soon"                                       |
| `status.due.*`           | Amber fill for "due", its text, secondary text and button label          |
| `danger`                 | Error messages and invalid fields. Never for wear                        |
| `scrim`                  | Backdrop behind sheets                                                   |
| `illustration.*`         | Bike drawing: frame, component, rim                                      |

Depth comes from these steps (`background`, `panel`, `surface`, `raised`), not
from shadows or outlines. Only menus have a shadow.

**Amber means "this needs you" or "do this".** It marks what is due or soon and
fills the main action. It never marks a selection: selected options, switches and
the focus ring use `foreground` on `background`, the selected row `selected`. The
one exception is the logo, whose upper half is always amber.

In light mode amber is only ever a fill with dark text. Amber text uses the darker
`status.soon.fg`.

## Status

Status is never told by colour alone. It always has its own shape and its own words:

| Status | Look                                            | Words           |
| ------ | ----------------------------------------------- | --------------- |
| Due    | filled amber pill, bold warning icon, dark text | "10 km over"    |
| Soon   | amber text, bold clock icon, no fill            | "60 km left"    |
| Fine   | plain text                                      | "1,170 km left" |

The words are `small` (14) on phones too, one step below the title of their row.

- **Bars show what is left**, never what is used up. A bar is amber when the part
  is soon or due, otherwise `gauge`. It is decoration (`aria-hidden`); the value
  next to it says the same. The exceptions are the rule card and the parts of a
  ride, see below.
- **Every distance says what it is**: "left" or "over" for a rule, "ridden" for
  distance behind the part. Where a column header says it, the cell doesn't repeat it.
- **Due card**: the most urgent job on a page is an amber card at the top of its
  list, with a title ("Wax Chain B"), why ("10 km over, every 500 km") and its
  action as a dark button. One per page.
- **Rule card**: a service rule on a part. Its bar fills with what was _ridden_ since
  the last service, up to the thick mark of the active interval; thin marks are the
  other intervals it could use, a thin line runs on to the longest. Opened, it lists
  them with an icon each, which also sits above the mark: factory for the
  manufacturer, light bulb for ours, person for the user's own. A tap switches at
  once, with Undo. An interval in another unit is only in the list. Newer guidance is
  offered in a box with "Use" and "Keep", never applied by itself. "Manufacturer"
  is only listed where the part's own brand has a value. Ours says how far it reaches:
  "For this model", "For this brand" or "General value". "Push back" shows
  once the rule is soon or due, before that there is nothing to push back.
  It is always only its icon, with a tooltip. On waxing there is "Sounds dry" between
  the two, at any time: one tap makes it due at once, with Undo. The card says "Sounds
  dry" instead of what is left and "Noted at 380 km, Dec 29" below the bar, and only
  "Log wax" is left to do. Closed, it has only the service's icon, the title, the
  interval and the status. Whose interval it is and "Email reminder on" come once it is
  opened; the list has the names: "Manufacturer", "Our recommendation" (never
  "PartCycle"), "Your own". On the due card "186 km over" stands beside the interval, so
  the title has the whole width. Opened, waxing and sealant also say what is on the part
  now, right below the bar: "On the chain: Silca Secret Chain Blend, since Nov 20", "In
  the tire: …". The name wraps, it is not cut off. The line is gone if the product is
  not known or the chain was lubed since.
- **Wear card**: what is measured on a part (elongation, thickness, tread depth), built
  like the rule card; the day it was last measured comes once it is opened. The bar
  fills with the wear since the part was new, or since the first measurement where new
  parts differ. The limits to choose from say when they are reached if it goes on like
  this ("in 1,300 km") or that they are "reached". That we have no value is said, not
  hidden ("No value, go by eye"). Once the active limit is reached, the card is the due
  card ("Replace Chain B") and moves to the top, before any service, also when that
  comes from switching.
- **Product of a service**: its name is a second, muted line below what was done
  ("Waxed"), in a part's history and in the log. Below it, what the chain was like:
  "Before: getting dry, wet".
- **Parts of a ride**: the bar runs along the row and fills with what was _ridden_ up
  to and including the ride, towards the limit. The piece the ride added is
  `foreground` at the end of the fill, with its share of the interval beside it
  ("+8%"). Once over, a mark shows where the limit was. A rule whose days run out
  first has no such piece, the ride took nothing of it.
- **Badges**: the side menu shows "1 due" as a pill and "5 days" as soon next to a
  bike. Rides carries a neutral badge with the number of rides that need a decision.

## Bike drawing

The solid grey bike is the app's signature; keep it on the garage, the bike page
and every empty state.

- Frame in `illustration.frame`, tyres, drivetrain and cockpit in
  `illustration.component`, rims and spokes in `illustration.rim`. No card behind it.
- Due parts are redrawn in `primary`, on all four bike types; soon parts stay grey.
  Tires, rims and the front rotor light up behind the frame, everything else on top.
- On the desktop the selected part and the one under the pointer are drawn in
  `foreground`. A due part stays amber and gets a `foreground` outline instead.
  Pointing at a part in the drawing marks its row, a click selects it.
- The drawing is decoration: the list or table next to it names every part, so
  nobody has to read or hit the drawing.

## Typography

**Google Sans Flex** for everything (OFL, self-hosted). Numbers always use tabular
figures, so there is no separate font for them. Weights: 400 for text, 500 for
names in rows and tonal buttons, 600 for headings, values, the main action and
whatever is selected. Nothing heavier.

| Token     | px  | Use                                                       |
| --------- | --- | --------------------------------------------------------- |
| `label`   | 12  | Navigation bar, badges, key caps                          |
| `caption` | 13  | Table headers, counts in the side menu                    |
| `small`   | 14  | Secondary lines, status, labels; **body text on desktop** |
| `body`    | 16  | Body text on phones, titles of cards and rows there       |
| `lead`    | 18  | Bike names, headings in the main column on desktop        |
| `title`   | 22  | Sheet and pane titles, values in desktop tiles            |
| `figure`  | 24  | Key figures on a part                                     |
| `heading` | 28  | Page titles                                               |

Every card and row in a list has its title in the size of the body text (16, on
desktop 14). Only the title of the due card is one step larger (`lead`, 18, on
desktop `body`, 16), so it does not get lost on the amber.

Sentence case everywhere, no uppercase labels.

## Shape and density

| Radius | px  | Use                                     |
| ------ | --- | --------------------------------------- |
| `xs`   | 4   | Inner corners between list segments     |
| `sm`   | 8   | Menu items                              |
| `md`   | 10  | Table rows, icon buttons on desktop     |
| `lg`   | 16  | Text fields, toasts, menus              |
| `xl`   | 20  | Outer corners of a list group, cards    |
| `2xl`  | 28  | Top corners of sheets                   |
| `pill` |     | Buttons, search, nav items, status pill |

| Size (`size.*`) | Phone                     | Desktop                    |
| --------------- | ------------------------- | -------------------------- |
| Buttons         | 48 (`touch-target`)       | 36 (`control-dense`)       |
| Main action     | 56 (`action`), full width | 36; 56 below text fields   |
| List row        | 64 (`row`)                | 52 (`row-dense`) in a pane |
| Table row       |                           | 38 (`table-row`)           |
| Side margin     | 16                        | 28                         |

Anything tappable on a touch screen has a hit area of at least 48 px, even if it
looks smaller. The dense desktop sizes are for a mouse only
(`@media (pointer: fine)`); a tablet with a wide screen keeps the touch sizes.

## Layout

**Phone (below 1024 px)**: title row, content, navigation bar with Garage, Rides,
Parts and More. Actions on a part open as a sheet from the bottom.

**Desktop (from 1024 px)**: side menu, main column, detail pane.

- **Side menu**: 232 px with names, or 72 px with icons. It lists the bikes under
  Garage with their status; Import and Settings are entries of their own, so there
  is no More. A mouse on the closed menu opens it over the page after 0.12 s, and it
  closes again once the mouse is gone; nothing moves. The button at the top opens or
  closes it for good: then the page makes room, and the browser remembers it.
  Open for good, it has the logo at the top, which leads to Garage, and the button to
  the right of it. Closed, also under the mouse, there is only the button.
- **Main column**: a sortable table with a heading per group. It answers "what is
  next" without a click.
- **Setting up a bike** is one page on wide screens (from 1280 px), three steps on a phone:
  kind of bike, then a line per part with the day it was mounted and its reminders. The
  pane has the bike with the part under the pointer lit, name, distance, what is added
  and the button (`Ctrl ↵`). A reminder is there only as long as its part is ticked.
- **Brand and model** while setting up a bike: on wide screens a column of the table. A click
  turns the cell into two small fields side by side (`setup/make-cell.svelte`) with the
  suggestions below; below 1536 px they take the room of "Mounted", too. Tab goes from brand to
  model and on to the next part, `Enter` and `Esc` leave. On a phone they are the second line of
  the part; a tap on it opens a sheet with "Next" for the part after it, and only the checkbox
  unticks. A front part offers what the rear one has, and the other way round. Reminders with
  the usual interval take the one that is usual for the brand or model; one of the rider's own
  stays.
- **Picking reminders** while setting up a bike: on wide screens each part has one line. Closed
  it shows the reminder, with several the first one and "+N", and lists all of them under the
  mouse. Open (`setup/remind-field.svelte`) it is inverse, and a small window (480 px) lists all
  services of the part to tick: "Usual" first, then "More". A ticked one has the day of the last
  service and a pencil that leads to its interval in the same window; one without an interval asks
  for it first. `Esc` leads back one step. Phones have a list and a page for the interval.
- **"Set up"** at a part without a reminder never creates one right away: it opens the form with
  the service and whose interval counts (`parts/remind-sheet.svelte`), in the pane on wide
  screens and as a sheet on phones, like the other actions on a part.
- **Picking a day** uses our own calendar (`ui/calendar.svelte`), not the browser's. It
  opens in a small window (320 px) right at the day, so the list stays put, and in a sheet
  on phones. A tap on the month leads to the months of a year. Days to come cannot be
  picked, today has an outline, the picked day is inverse. What is picked holds at once;
  "Done" only closes, "Reset" goes back to the usual. One sentence says what then counts.
  Shared parts: `ui/calendar.svelte` (the month), `day/day-window.svelte` (the window or
  sheet around it), `day/day-field.svelte` (a row of a form with name and day) and
  `day/moment-field.svelte` (the same with a time below the month). A new form with a day
  uses one of the last two, never the browser's date field.
- **Detail pane**: 344 px, 392 px from 1536 px. Clicking a row fills it, a double
  click on a part opens its page.
- **Every form opens in the pane** on wide screens (from 1280 px), never as a dialog in the
  middle: log service, swap, edit part, edit, retire or delete a bike, edit an entry of the
  log, delete the account. The page makes room and stays in use; there is no scrim. Over a
  part the form takes its place and has an arrow back to it, otherwise a close button. `Esc`
  leads back, `Ctrl ↵` saves. A click on something else in the page closes the form and does
  what it says. A new form uses `ui/sheet.svelte` inside `<main>`, which is a sheet on phones
  and the pane here, or a form of `parts/part-pane.svelte`. Small windows at a field (a day,
  a menu) stay at that field.
  A part opened from "Parts on it" has an arrow back to the part it hangs on; picking
  another one in the table or the drawing starts anew.
- **Parts on it** (pane and phones): the name over the full width, below it the next
  service on the left and what is left on the right, then the bar over the full width.
  The icon says what the part is, so its type is only there for screen readers; a side
  ("Left") is written. Without a rule: "No reminder" and what it has ridden. No arrow in
  the pane. The part's page on wide screens has room for the usual row.
- **Name of a part**: without one of its own it goes by brand and model, else by what it
  is ("Front tire"). The field stays empty then and shows that name as its placeholder.
- **Settings**: a page below them (Intervals.icu) opens in the pane beside them and keeps
  its address. Its row is marked `selected`; `Esc` and the close button lead back.
- **Notification settings**: one list per channel (Email, later Push): the channel with its
  switch on top, the kinds of notification nested below it. Kinds of a channel that is off
  show as off and can't be switched.
- **Address of one thing** (`/rides/…`, `/parts/new`): wide screens open it in the pane beside
  its table, phones as a page. A part has a page of its own on both; the address of one of
  its forms (`/parts/…/edit`) opens that page with the form in the pane.
- **The arrow at the top of a page** leads to the page that was open before, like the
  browser's way back (`goBack` in `shared/way-back.ts`). The tabs of a bike count as one
  page. Only a page opened directly leads to the one above it.
- **Hover** shows row actions (log service, swap, more). The same actions are in
  the row menu and the pane, so they never depend on hover.
  Rule and wear cards are tinted where a click opens or closes them: all of a closed
  card with its bar, the top of an open or due one.
- **Keys**: arrows move the selection, `L` logs service, `S` swaps, `/` searches,
  `Esc` closes the pane. Buttons show their key as a cap.
- Below 1280 px the menu starts closed.
- **Scrollbars** take no room: with a mouse, a 4 px thumb in `border-strong` lies over
  the edge of what scrolls and grows to 8 px in `muted` under the pointer. It can be
  dragged, and a click next to it jumps there. The page's bar sits beside the detail
  pane. Touch screens and forced colours keep the system's own. In the web app:
  `Scrollbar` with `scroll-area` on the element that scrolls.

## Emails

One layout for every email (`server/crates/api/templates/email.html`); a
sender only says what is in it. It is the phone layout without the app around
it: the page title, a segmented list, the amber main action, other actions
tonal.

- Mail apps know little CSS: tables, inline styles, no web fonts (Google Sans
  Flex only where it is installed).
- The only image is the app icon, loaded from the web app. Mail apps often
  block images, so the name next to it is text.
- Light is the base; dark mode is swapped in where the mail app follows the
  device.
- The colours are copied into `server/crates/api/src/mail/theme.rs`; a test
  fails when they differ from the tokens.
- What each email looks like: `server/crates/api/tests/snapshots/*.html`.

## Components

| Component                    | Rules                                                                                                                                                                                                                                                                                                                                                                                         |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Segmented list**           | The base of every screen. Rows in `surface`, 2 px apart (`space.segment`), inner corners `xs`, outer corners `xl`. A row has a leading icon (24), name, secondary line, value with bar. Nested rows use `panel` and are indented to the name.                                                                                                                                                 |
| **List row** (`ui/list-row`) | A row of a list of things that happened or are there: history of a part, log, rides, stock. Icon (24, 20 on desktop) and title, the day or number on the right of the title, details below over the whole width. Where a click opens the form to edit it, a pencil before the day: on phones always, on desktop under the mouse or with the keyboard. Use it for every new list of this kind. |
| **Section label**            | `small`, medium, `muted`, above a list. No divider lines.                                                                                                                                                                                                                                                                                                                                     |
| **Button**                   | _Main_: `primary` fill, one per screen. _Tonal_: `raised`. _On a due card_: `status.due.fg` fill with `status.due.action` text. _Icon only_: no fill, with `aria-label`.                                                                                                                                                                                                                      |
| **Choice row**               | One round `raised` track, the selected choice is a `foreground` pill in it, 4 px from the edge (desktop 3). For choices (Stock / Retired, Metric / Imperial, Parts / Log / Rides). Too many for one line: single pills that wrap.                                                                                                                                                             |
| **Action row**               | Tonal buttons side by side, 8 px apart, each a pill of its own (Service / Swap / Unmount). Never on a track: that means a choice.                                                                                                                                                                                                                                                             |
| **Status value**             | Due pill, soon text or plain value, see [Status](#status).                                                                                                                                                                                                                                                                                                                                    |
| **Bar**                      | 6 px high, 84 px wide in rows, 64 px in tables.                                                                                                                                                                                                                                                                                                                                               |
| **Navigation bar**           | 80 px on `panel`. The current item has a 56 × 32 pill in `selected` and a filled icon.                                                                                                                                                                                                                                                                                                        |
| **Sheet**                    | `panel` with a handle, icon, title, one line about the part, close button; main action at the bottom. Phones and tablets only; wide screens have the same form in the pane.                                                                                                                                                                                                                   |
| **Table**                    | 38 px rows without lines. Hover `surface`, selected `selected`, corners `md`. Numbers right-aligned.                                                                                                                                                                                                                                                                                          |
| **Text field**               | 56 px, radius `lg`, outline `border-strong`, label above. Focus: 2 px `foreground`.                                                                                                                                                                                                                                                                                                           |
| **Number field**             | A text field with the number centred in `figure`, the unit inside at the right edge in `muted`. With minus and plus the field sits exactly between the two buttons. In the web app: `ui/number-field.svelte`.                                                                                                                                                                                 |
| **Switch**                   | On: `foreground` track. Off: `track` with a `border-strong` thumb. The whole row is the target.                                                                                                                                                                                                                                                                                               |
| **Radio, checkbox**          | Selected in `foreground`, never amber.                                                                                                                                                                                                                                                                                                                                                        |
| **Toast**                    | Inverse (`foreground` ground), radius `lg`, with Undo. Replaces confirmation dialogs.                                                                                                                                                                                                                                                                                                         |
| **Empty state**              | The grey bike, one sentence, the main action, and other ways in as a list below.                                                                                                                                                                                                                                                                                                              |
| **Focus**                    | 2 px `foreground` ring, 2 px away, on every control.                                                                                                                                                                                                                                                                                                                                          |

The web app uses [shadcn-svelte](https://shadcn-svelte.com) (Bits UI + Tailwind).
Its variables are filled from the tokens in `web/src/routes/layout.css`:

| shadcn-svelte variable               | Token                       |
| ------------------------------------ | --------------------------- |
| `--background` / `--foreground`      | `background` / `foreground` |
| `--card`, `--muted`                  | `surface`                   |
| `--popover`, `--secondary`           | `raised`                    |
| `--primary` / `--primary-foreground` | `primary` / `on-primary`    |
| `--accent`                           | `selected`                  |
| `--muted-foreground`                 | `muted`                     |
| `--border` / `--input`               | `border` / `border-strong`  |
| `--ring`                             | `foreground`                |
| `--destructive`                      | `danger`                    |
| `--radius`                           | `radius.lg`                 |

`desktop:` applies from 1024 px with a mouse, for the dense sizes; `segments` makes
the children of an element a segmented list. Tailwind has a class for each token of ours: `bg-panel`, `bg-raised`,
`text-status-soon`, `rounded-xl`, `min-h-row`, `gap-segment`, `text-lead`.

## Icons

[Phosphor](https://phosphoricons.com) for everything general: **regular**, **bold**
at 16 px and below, **fill** only for the current nav item. Part icons are our own
([`design/icons/`](../design/icons/), 24 px grid, 1.7 px line), because
Phosphor has none: chain, cassette, bearing, brake, brake-pads, tire, wheel, rotor, hub,
fork, shock, headset, cockpit, sealant. The cassette also stands for the drivetrain.
They use `currentColor` and are decoration next to the part's name.

**What was done to a part** has an icon too, always with its word: a tool, a supply or a
movement, never the part alone, so the two kinds don't get mixed up in one row. Our own, in
the same style: wax, lube, clean, truing, grease (hub service), ratchet (freehub service),
lower-legs, air-can, damper (full service), and sealant. From Phosphor: syringe (bleed), eye
(check, pad check), arrows left and right (replace, as on "Swap"), toolbox (overhaul), ruler
(measure), plus and minus in a circle (mounted, unmounted).

- **Rule and wear card**: in front of the title. On an amber card the warning stands beside
  the value.
- **Choice of a service**: above the word on the track of a phone or a narrow pane, else before it.
- **Reminders to tick or add** (bike setup, "Add part"): in front of the title, too. On phones
  below 400 px the setup leaves out whose interval it is, so that the interval stays on one line.
- **History and log**: in front of what happened. The log names the part below it, with its own
  icon in 16.
- **Tables of parts**: muted and in 18, so that the part's icon leads. In front of the word in
  "Next service"; where the table is too narrow for that column, in front of the bar instead,
  with the word in the tooltip of the row.
- Not in the lists of parts on phones: the part's icon is there already.

Sizes: 16 in status and small hints, 20 in buttons and tables, 24 in lists and the
navigation bar.

## Installed app

The app can be added to the home screen (`web/static/manifest.webmanifest`). Its
icon is a chain link on the dark `background`, and it starts on that same colour in
both modes. The status bar takes the `background` of the current theme
(`theme-color` in `web/src/app.html`, kept current by `web/src/lib/shared/theme.ts`).

## Loading

A quick answer needs no indicator, so nothing shows for the first 0.3 seconds.

| What                   | Indicator                                                                                             |
| ---------------------- | ----------------------------------------------------------------------------------------------------- |
| Another page           | 4 px bar at the very top, a `foreground` piece moving on `track`. The old page stays and can be used  |
| Another part (desktop) | The same bar at the top of the detail pane. Table and menu stay as they are                           |
| Saving                 | A turning ring replaces the icon in the button. The label stays, and the button takes no second click |
| First start            | The chain runs around the grey bike                                                                   |
| Longer than 10 s       | "Still loading. Your connection seems slow." At the first start with "Try again"                      |

Loading is never amber. With reduced motion, everything that moves only fades
slowly. In the web app: `PageProgress`, `LoadingBar` and `Ring` in
`web/src/lib/components/loading/`, the `loading` prop of `Button`, and the start
screen in `web/src/app.html`.

## Motion

Motion shows where something came from; it never makes anyone wait. The new screen can
be used right away, and moving from row to row in a table has no motion at all.

| What         | Motion                                                         | Time   |
| ------------ | -------------------------------------------------------------- | ------ |
| Another page | The old one fades out, then the new one in. The menu stays     | 0.24 s |
| Detail pane  | Slides in from the right and out again, while the table adapts | 0.22 s |
| Form         | Like the pane; over a part it takes its place without motion   | 0.22 s |
| Sheet        | From the bottom; centred on tablets it rises a little          | 0.22 s |
| Side menu    | Its width; names fade in                                       | 0.2 s  |
| Toast        | Rises a little and fades in                                    | 0.2 s  |
| Scrollbar    | Its width and colour                                           | 0.15 s |

With reduced motion pages, pane, sheet and toast only fade, menu and scrollbar change
at once. In the web app: view transitions, started in `web/src/lib/shared/transition.ts` and
styled in `web/src/routes/layout.css`. Browsers without them change at once.

## Words

- "Log wax", "Log service": the button says what it records.
- **Push back** is the one term for moving a job to later.
- "left", "over", "ridden", as described under [Status](#status).
- Short and plain, no explanations of the obvious.

## Patterns

- **Log service**: types as a choice row with the due one selected, optional
  measurement, date, main action. Afterwards a toast with Undo.
- **Question after saving**: what we would like to know does not go into the form. It
  comes once the service is saved, in the same sheet or pane, and can be skipped or closed.
  After a waxing: "How was the chain before?", with what was on it ("After 490 km on
  Silca Secret Chain Blend"). An answer closes it, nothing is preselected unless the user
  tapped "Sounds dry" before. Not asked where there was no wax before, or a lube since.
- **Picking a product** from a long list: the field with the chosen one is the search
  field once tapped, results in a menu below. A tap on one closes everything.
  "Other ..." is always among the results.
- **Edit service**: date and note, on a waxing also the wax, picked as when logging it,
  and how the chain was before if that was answered.
- **Brand** and **Model** of a part are two fields that take any text. What the catalog
  knows is suggested in the same menu below the field, all of it before anything is
  typed; it closes when nothing fits. With a brand there are only its models. Without one
  there are those of all brands, named in full, and picking one fills in both fields.
  Picking a brand clears a model that only another one makes. Behind a tire stands what
  it is made for (Road, Gravel, MTB) and "tubeless" where it can be ridden without a
  tube, behind a brake what it is made for, behind brake pads their compound unless the name says it; all of it
  can be typed too, and those that suit the bike come first. Never the browser's
  own suggestion list.
- **Swap**: pick the new part (own stock or catalog), say where the old one goes,
  date and distance prefilled.
- **Retire** is for what is gone but was ridden (sold, worn, broken): it leaves
  lists and reminders, keeps its history and can come back. A bike takes its parts
  along or leaves them in stock.
- **Delete** is for entries made by mistake. Where it changes other numbers (a bike,
  a part) there is no Undo: a sheet says what is lost, and for something that was
  ridden the main action is "Retire instead".
- **Remove reminder**: at the bottom of the opened rule card, at once and with Undo,
  which brings it back as it was. The history of the part stays, and a reminder set
  up again later counts from the last service in it.
- **Push back**: presets in the unit of the rule, with the new due point. In the
  service sheet its tab stays whatever service is chosen: it is about the chosen one
  if that can be pushed back, else about the most urgent one, and names it.
- **Choosing between rides** that overlap: pick the one to keep, then a toast with
  Undo.
- **Ride**: its numbers, its bike, and what it did to the parts, as things stood
  right after it. A row says the job, what was left before ("Wax, was 28 km") and
  what was left after; a job done since is named ("Waxed Nov 20"). What was due or
  soon shows, at least three parts; the rest and the parts that do not count the
  ride are folded. Wide screens show rides as a table with the ride in the pane.
- **Part page** on wide screens (from 1280 px): the bike with the part lit and four
  figures, the wear curve for parts that are measured, what is mounted on it, and the
  history as a table with where it was and how far it had been ridden by then,
  over the full width; the note column shows only if there is a note. The pane has the
  service rules, the actions and the facts; forms open there. Without a bike
  there is no drawing and the figures are one row.
- **Wear curve**: measured values over the distance ridden, never over time. A solid
  line up to the last value, dashed straight on to the limit, and "about" in the words,
  because it is a guess. The active limit is a strong line ("Limit, manufacturer"), the
  others are thin ones that say where they are reached. On the same axis below: services as dots (what is due in
  amber) and a bar per time on a bike. Until something is measured, an example is
  drawn in its place under a half-transparent layer, labelled "Example". "Measure to
  show the diagram" and the button stand right on the layer, without a box of their own.
  A mouse, a tap or the arrow keys read it: a line jumps to the closest thing drawn
  and a box says what happened there, when, and on which bike. Only what is known or
  marked as a guess is read, never a value between two measurements.
  Phones have it below the actions, laid out for their width: a limit has its value and
  name on its own line, the axis says only today and the guessed end, and what a tap or a
  drag reads takes the place of the two lines above the curve, clear of the finger. Of the
  services only one kind is drawn, a bar per bike only from the second bike on.
- **Not available yet**: a function that is designed but does not work yet stays in
  its place, in `muted` with a neutral "Coming soon" badge. A button without room for
  the badge is dimmed; pressing it says so in a toast, and a mouse gets a tooltip.
  Never amber, and never the short "soon", which is a status. In the web app:
  `web/src/lib/components/coming-soon/`.
- **Bike page**: Parts, Log and Rides. Groups with something due or soon come first
  and start open. On wide screens all three have the same build: drawing and four
  figures, a table, the pane. From tab to tab the top stays where it is.
- **Add part** on a bike (wide screens) only offers what that bike has a spot for and
  starts with a kind it is missing. It asks for the spot only if there are several, and
  never for the bike or the stock; spares from stock come first.
- **Log** on wide screens: a line per entry with its part, by month, to filter and
  search. The pane has the entry with its note, then its part as it is now, with the
  entry marked in the part's history. Services and measurements can be deleted there,
  with Undo.

## Accessibility

Target WCAG 2.2 AA. All text pairs reach at least 4.5:1 in both modes; the lowest
is 4.73:1 (`status.soon.fg` on `selected`, light). `border-strong` and `gauge`
reach at least 3:1. `border`, and an amber bar on `track` in light mode, do not:
neither may be the only sign of anything.

## Ideas, not decided

The design boards show a few things the app can't do yet. They are ideas, not
requirements; build them only once they are agreed. "Decide per ride" and the
comparison are already in the app, marked "Coming soon":

- matching the bikes of a Strava export while the import is still running
- "Decide per ride" for imported rides without a bike
- comparing the old and the new part when swapping
- "Running low" for parts in stock
- an estimated date next to the remaining distance
