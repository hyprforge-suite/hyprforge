# The Hyprforge design system

What every Hyprforge window is built from, where each piece comes from, and
where a new one goes.

It is code, not a style guide. Every entry below names something an app
calls. Two crates hold it:

- **`hyprforge-look`**: the tokens. One `Theme`, no iced, so the lock
  screen, the greeter and a daemon with no window read the same struct.
- **`hyprforge-ui`**: the iced half. Sizes, drawn marks and widgets, built
  only from those tokens.

`hyprforge-files-core` keeps Files' own sizes (grid, menus, sidebar) in its
`density.rs`. Everything that is not about files lives here.

## The rule

**A widget that is not about one app's subject belongs in `hyprforge-ui`,
written once.** Files' path bar is about files and stays in
`hyprforge-files-core`. The panel that hangs under it is not, and lives here
as `suggestions`, so Settings' search can use the same one.

The test before writing a widget in an app: *would another app draw this
the same way?* If yes, it goes here, even with one user, because the second
user arrives with its own copy otherwise. That already happened twice:

- Media's path bar (`hyprforge-media/src/view.rs`) duplicates Files'
  breadcrumbs.
- Settings' search palette was the same list-under-a-field this crate now
  has. It is retired, not moved: the field is at the top of the sidebar
  and its results replace the page, as `LinkRow`s, so nothing is left to
  move onto `suggestions`.

Media's path bar is still owed a move onto the shared pieces.

And never a colour constant in an app. A missing colour is a missing
`Theme` role. See "Tokens".

## Tokens: `hyprforge-look`'s `Theme`

Resolved once per process by `hyprforge-appearance`'s `look::resolve`, from
settings the user already controls, and installed with
`hyprforge_ui::theme::init`. "Follows Hyprland" means the value is the one
the running compositor reports (`hyprctl getoption`, only when it says
`set`), and failing that the one the Settings app stored in
`appearance.toml`. Asking the compositor is what sees a colour written by
hand in `hyprland.lua`, which is how most configs set their borders; `set`
keeps Hyprland's own default — white, for the active border — from ever
becoming a colour here.

| Token | Means | Source |
|---|---|---|
| `accent` | selected, and nothing else | **Hyprland** `general:col:active_border` (a gradient's first stop) |
| `rounding` | the window's corner; every radius derives from it | **Hyprland** `decoration:rounding` |
| `font`, `font_size` | body text | desktop: gsettings `font-name` |
| `mono_font` | paths, keys, config lines | desktop: gsettings `monospace-font-name`, if fontconfig has it |
| `font_scale` | multiplies every text size | desktop: gsettings `text-scaling-factor` |
| `surfaces.root` → `sidebar` → `card` → `row` | four elevation steps | **Hyprland's hue** `general:col:inactive_border`, at each step's own lightness |
| `surfaces.card_border` | hairlines, the "you are here" chip | **Hyprland's hue**, as above |
| `surfaces.text` | content | `Theme` default |
| `surfaces.text_dim` | metadata | **Hyprland's hue** at half the surfaces' saturation |
| `success`, `warning`, `error` | state | `Theme` default |
| `info` | "this is somewhere else": remote, mounted | `Theme` default |

The surfaces take the inactive border's hue and saturation — capped at
`SURFACE_SATURATION`, 25% — and keep the lightness of the step they are.
So a Dracula border (`#282a36`) gives the Dracula ramp this was drawn to,
a grey border gives grey, and a red one tints the window red without
lightening it: contrast against text never depends on what the border
is. The lock screen's `background` and `surface` follow the same way.

Known gaps, written down so nobody assumes otherwise:

- The state colours do not follow Hyprland. Hyprland has none, and
  borrowing a hue for "error" would stop it meaning error.
- Border *widths* are 1px constants in the widgets. `general:border_size`
  is not read.
- A colour changed while an app is open is seen by that app's next start:
  the look is resolved once per process.

## Sizes: `density`

Every size is a ratio to `theme::BASE_TEXT_SIZE` at 100% scale, so a user at
125% gets taller rows rather than clipped text. Never write a pixel height
into an app.

**Two densities, one per process.** `Density::Compact` is what Files, Media
and the process manager draw, and what a process gets if it never calls
`density::init`: every number in the Compact column below is today's. The heights, radii
and type bases are pinned by
`compact_reproduces_every_number_it_had_before_density_existed`; a row's
text sizes, padding, stripe and gap, the dot and the `row_field` cap by the
tests in `layout.rs` and `widgets.rs`.
`Density::Comfortable` is the Settings app's look. `init` is first-call-wins,
like `theme::init`; `active` reads it. The functions below keep their
signatures and answer for the density in force, so a widget Settings already
calls takes the new size without a call site changing. Tests that need
Comfortable use `density::testing::with`, a thread-local that cannot race
the rest of the binary.

| Size | Compact | Comfortable |
|---|---|---|
| `field_height` | 28 | 36 |
| `glyph_button` | 26 | 36 |
| `control_height` (new): a dropdown, field, button and segmented track | = `field_height` | 36 |
| `control_width` of `ControlWidth::{S, M, L}` (new) | 120 / 240 / 360 | 120 / 240 / 360 |
| `setting_row_height` | 52 | 64 |
| `sidebar_row_height` (new) | row + `spacing::XS` = 32 | 40 |
| `row_gutter` (new): where the "changes waiting" dot lives | 0 | 14 |
| `inner_radius` | rounding x 1/2 = 6 | rounding x 2/3 = 8 |
| `nested_radius` | inner x 2/3 = 4 | rounding x 1/2 = 6 |
| `outer_radius`, `card_radius`, `row_height`, `bar_height` | unchanged | unchanged |
| `page_title_size` (new, unscaled) | 20 | 28, on a 34 line |
| `VALUE_TEXT_BASE` (new): values, hints, control text | n/a | 14 |
| `CONTENT_COLUMN_MAX` (new, the unscaled 100% base) and `content_column_max` (that, through the font scale: what the bars and a page's column both ask) | n/a | 760 |
| a setting row's label / hint (unscaled) | 13.5 / 11.7 | 15 / 14 |
| `status_dot` | 7 | 6 |
| `section_label` | spaced capitals, dim, 11.05 | as written, 14 regular weight, dim |
| `setting_row`, `setting_list` | striped, 2 apart | no stripe, a `theme::hairline` drawn inside the row's own top pixel, so the pitch is exactly the row height (64 at 100%, scaled) |
| `row_field` cap | 340 | `control_width` L (360) |

| Function | What |
|---|---|
| `ROW_TEXT_BASE`, `META_TEXT_BASE`, `SECTION_LABEL_BASE`, `VALUE_TEXT_BASE` | the type ramp: content, metadata, section labels, values |
| `row_height`, `setting_row_height`, `SETTING_ROW_GAP` | a list row; a Settings row, and the gap between them |
| `hint_size`, `hint_line_height` (and `LINE_HEIGHT_RATIO`, iced's 1.3) | a hint's scaled size, and one line of it: what a page sizes a two-line hint slot from |
| `bar_height`, `field_height`, `glyph_button`, `control_height` | the header bar, a field in it, a square icon button, a control in a row |
| `outer_radius` → `card_radius` → `inner_radius` → `nested_radius` | the radius ladder, each a fixed fraction of `rounding`: window, card, control, control-inside-a-control |

In Comfortable a list's own left edge is one `row_gutter` (14) left of the page's
content column, and the "changes waiting" dot hangs in that gutter, its right
edge 12 before the row's label. Two left edges follow from that, and the
approved pictures show both: a **page's title and its crumbs** sit at the
column edge, where the row hairlines start; a **section label** sits level with
the row labels, 4 further in. `page_heading` and `section_heading` produce
them. A row has 12 above and below its text (a one-line row is the 64 floor).

`theme::spacing::MS` (12) is the step between `SM` and `MD` the suite kept
writing as `SM + XS`; `theme::hairline` is `card_border` at 55%.

## Marks: `glyph`

Drawn, not typed, because a font's symbols are a different shape on every
machine:

- `nav` (back/forward/up, and down: with forward, a disclosure's open and closed — the process manager's app rows), `sidebar`, `side_panel`
- `view` (list/grid/columns)
- `page` (each Settings page)
- `Chevron` with `chevron`: a thin chevron (`Right`, `Down`) in a box exactly as big as its ink, so one ending a row ends on the row's right edge
- `Mark` with `mark` (marks that are no page, outline on the design's 24 grid in one weight: `Check` the tick on the Undo bar, `Home`, `Person`, `Moon`, `Search`, `Panel` (the sidebar toggle's outline), and `Power`, `Desktop` and `Wifi`, and `Lock` (a padlock: a secured network's row), which the groups use because the page marks of those names are a battery, tiled panes and a smaller wifi; `#[non_exhaustive]`, more arrive with the shell)
- `signal` (with `signal_bars`, the strength-to-bars rule), `battery`
- `eject` (a triangle over a bar: a mounted drive's row in Files' sidebar)
- `star` (a filled five-pointed star: a starred file's corner in Files' listing and grid)

**Why Files' and Media's path bars are not on `breadcrumb`.** They are a
different widget about a *path*: mono type, the current folder in a chip, every
crumb a drop target, shortened to fit, turning into a text field on a click.
Folding them onto `breadcrumb` would lose all four or grow options nobody else
wants. Media's copy of Files' is a debt owed to a shared path bar in
`files-core`, not to this; do not "unify" them by accident.

## Widgets: `widgets`

Each is `hyprforge_ui::widgets::<name>`.

| Group | Widgets |
|---|---|
| Text | `scaled_text` (every text goes through it, so `font_scale` reaches the screen), `meta_text`, `hint_text`, `section_label` (a `Text`, so it cannot carry an indent; `section_heading` is the Comfortable heading above a list, indented to the row labels), `spaced_caps`, `config_line`, and `clamped_text` (a `ClampedText`): text cut to N lines, or to its width when unwrapped, with `ELLIPSIS` where it was cut — measured with the renderer's own paragraph in layout, cut between graphemes by binary search (`clamp`), because iced has no ellipsis and a clipped box slices the last line through its letters (Files' grid and list names) |
| Selection | `selectable_row_style`: the one rule, accent means selected and hover never shares it. `Tint` for a row mark's role |
| Fields | `inset_field_style` (the recessed box Files' path bar and every search share), `inset_input_style`, `search_field` (Compact leads with a ring, as Files' path search always has; Comfortable with `Mark::Search`, the magnifier), and `token_field`: a search field holding finished tokens between the magnifier and the cursor (Files' `ext:rs` chips) |
| Under a field | `anchored` (an `Anchored`): hangs one element under another, at its width, as an overlay; placed from the anchor's own layout, because a window cannot ask where a widget landed. `suggestions` (of `Suggestion` rows): the list that hangs there, with a heading line, an empty message and the shared row look |
| Controls | `toggle` and `toggle_style` (24 tall in Comfortable, and its off thumb the dim text colour on the border-grey track, in both densities (Compact's was a dark one until the owner asked on 2026-12-02 that Files' and the process manager's change too); iced draws the track twice as wide, so 48, where the design drew 44), `value_slider`, `stepped_slider` with `step_index`, `slider_style` (in Comfortable the track is width M and the readout stands before it, dim; an empty readout draws nothing), `segmented`, `segmented_choice` (in Comfortable equal segments filling width L for three or more options and M for two), `segment_style` with `SegmentLook`, `dropdown_style`, `dropdown_menu_style`, `tri_state` (Any, Yes, No: three buttons in Compact; in Comfortable a three-way choice at width L, one control tall, so it ends where the other controls do), `field_pair` (two `text_field`s of width S with 12 between, 252 at 100%, as a row's control so a pair ends on the shared right edge — never a bare `row!` of two fields, which sits at the left). **`dropdown`** (an `Element`: in Comfortable iced's `pick_list` with its own handle off and a thin drawn chevron laid over it, the pictures' look; a value wider than the room before the chevron is shown cut with an ellipsis — a path keeps its end, the file name, anything else its start — in the closed face and the open list alike, while the value chosen and the message sent are always the whole one) (and **`dropdown_saying`**: the same with words in the dim colour while nothing is chosen, gone once something is — "Choose…", "Select a monitor") and **`text_field`** (iced's `text_input`): one `control_height` and a `ControlWidth` class (S 120, M 240, L 360), never a raw number, 14 text, the inset look; in Compact they take `field_height`. Every one of these, the buttons and the search field is one height in Comfortable (36) and their right edges meet the setting rows' (a row's end less its 4 padding) |
| Buttons | `primary_button`, `secondary_button`, `danger_button`: in Comfortable one control tall, 14 text, padded 16 a side, at least `BUTTON_MIN_WIDTH` (96) wide through a strut inside the button, so a longer word still hugs |
| Layout | `section`, `divider`, `vertical_divider`, `split_handle` (a draggable `vertical_divider`, `SPLIT_HANDLE_WIDTH` wide; `split_ratio` is where a drag leaves it), `row_field`, `page_header`, `setting_list`, `setting_row`, `SettingRow` (the same row built a part at a time; **in Comfortable a row narrower than 520 — scaled with the text — whose control would leave the label under 240 puts the control under the label's words, left-aligned at its own width, instead of squeezing the label: decided in layout from the width the row is given, not the window's, so it needs no page code. A switch and a short (S) field never move; a medium or long control does once the label would be squeezed; a link row never does. A control that asks for the whole width is held to width L, and a row given no width is laid out finite; the row's 64 floor holds on a line and the stacked row is its label, 8 and the control between its 12s), `setting_row_style`, `section_card` (`section`'s raised frame with no label over it), `hero_card`, `status_dot`, `pending_bar`, `undo_bar`, `pending_label`. In Comfortable `pending_bar` and `undo_bar` are one 64 band on the `card` surface with an opaque `card_border` line across the top (the approved picture, `s06.png` and `mock-c.html`; the spec's sentence said the sidebar fill and the 55% hairline, which the picture does not show), the content held to `content_column_max` and 4 in from each edge of it; `undo_bar` is the same frame after an Apply, a tick and what was saved with Undo, or the reason there is no Undo and no button |
| Navigation | `nav_sidebar` (of `NavGroup`s of `NavItem`s) and `nav_row`: an app's places down its left side, grouped under spaced-caps labels, each an optional mark, its name and an optional badge, the chosen one in the selection fill — Settings' pages and the process manager's tabs. `nav_rail`: the same groups collapsed to a `NAV_RAIL_WIDTH` strip of their marks, the name in a tooltip and a badge as a dot (Settings' collapsed sidebar). `sidebar_toggle`: the show/hide square, filled while it shows. **Comfortable:** rows 40 with 15 text, 12 of padding and a 12 gap after the mark, rounded at the control radius; a sidebar padded 16 and 12 with its rows touching and its groups 12 apart (Home, a gap, the seven); the rail's squares 40 and 4 apart with a short `card_border` line between blocks, its badge a warning-colour dot on the mark's top-right (Compact keeps the accent); the toggle a 36 square drawing `Mark::Panel`, an outlined panel in the dim colour (Compact keeps the filled half-panel). `nav_sidebar_with` and `nav_rail_with` take an element for the top — Settings' toggle and search field on one line, 16 above the first group; the rail's, the toggle and a magnifier, with a line under them |
| Panels | `panel_tabs`: words across a docked panel's top, the chosen one over an accent underline. `fact_row` and `fact`: a dim label at a fixed width and its value beside it, so a panel's values line up (Files' Properties inspector). `stat_tile`: the same fact as a figure — dim label, the figure at 18, a dim note, no card — for a grid of a few facts read at a glance; `warn` puts the figure in the warning colour (Processes' Performance page) |
| Badges | `chip` (something the system says about a row, in a state colour), `removable_chip` (something the person typed and can take back: neutral, with a ×), `keycap` |
| Previews | `change_row` (with `Change`): what something is now, an arrow, what it would become, in two columns that each wrap on their own; unchanged rows dim, a refused one in the error colour with its reason under it (Files' bulk rename) |
| Places | `breadcrumb_trail`: the same without the chevron after the last place, for a trail that is the whole text — a search result's hint saying where it lives; `breadcrumb` is for above a title, where the last chevron points at it. `breadcrumb` (of `Crumb`s: a place that can be gone to is a link, one that cannot is plain text; a drawn chevron after each, 14 dim, the text colour under the pointer) and `page_heading`: an 18 tall crumb line that is there even when empty, 4, then the title at 28/34, both at the column edge. `LinkRow`: a `SettingRow` whose control is a dim state phrase (`value_tone` of `Tint::Warning` for one that needs a look) 12 before a drawn chevron ending on the controls' right edge, pressable along its whole width (`trailing`, called once per element: a verb button or small glyphs — the lock and signal bars of a network — after the value, 16 apart in their own boxes, the last 20 before the chevron, where a value would end; `chevron_space`, an empty box as wide as that gap, the chevron and its padding, which a row with no page of its own puts after its verb so the verb ends where a linked row's does; `selected` holds the hover surface on for the row Enter would open — the same `row_tint`, no colour of its own), the chevron's ink ending 6 short of the controls' edge and the state 20 before it, as the pictures measure, with an optional mark centred in a 22 box 16 before the label and the gutter dot (`waiting`) — Home and a group's page are lists of these. `state_line`: an optional mark (in a 22 box, so the words start 38 in whatever size the page draws it) and one 15 line in the text colour on nothing, optionally pressable. `SettingRow` takes `mark` and `waiting` too |
| Charts | `level_chart` (of `LevelPoint`s: a place across, an optional level 0 to 1 — `None` is a gap and is drawn as nothing, never a line to zero or through it — and `lighter` for a stretch that is plugged in: charging, full or held at a limit): a thin text-colour line on an opaque fill mixed from the page colour toward the dim text colour, a step lighter where `lighter`, a `card_border` foot, and dim 12 hour labels under it (the first at the left edge, the last at the right, the rest centred). The height given is the plot's. Readings may come in any order (drawn in time order; a non-finite place is skipped like a gap). Points are cut to the lowest and highest of each pixel column, so a sharp dip survives. The fill is mixed from the page background, so on a card it would be a step off. the geometry is cached and rebuilt only when the data or size change, and a lone reading is a dot. Opaque colours because `iced_wgpu` and `iced_tiny_skia` blend translucency differently (Battery and power's last 24 hours) |
| Lists | `show_more_row`: "Show 9 more" as a list's last row — dim, pressable along its whole width, no control, the 64 floor and the hairline above. The Kept awake by button is a control inside a row, not this |
| Dialogs | `confirm_dialog`: a yes or no, with a diff to read. **`FormDialog`**: anything with fields, a warning or a picker — a card with a title, `row`s (the page's own `SettingRow`s in a `setting_list`) or a `body`, one `danger` sentence in the warning colour or an `error` that replaces it, and a foot of Cancel (`cancel_label`) and the verb (`verb`, `busy`, `without_verb`) with `remove` at its left; `cancel_message` and `confirm_message` are what Escape and Enter send, so a host wires the keys to the same messages as the buttons. The verb is filled in the text colour with the window's colour for its words — never the accent, because a confirm is neither selected nor on. `view(pane_width, scale)` is the card alone: `dialog_width` (600, or the pane less 24 each side) with its height its content and the body scrolling inside while the title and foot stay, or — when `dialog_fills_pane`, a pane under 640 — the whole pane, square, the foot pinned to the bottom. Sizes: `DIALOG_WIDTH_BASE`, `DIALOG_NARROW_PANE`, `DIALOG_TITLE_BASE` (20 on a 26 line, semibold), `PICKER_LIST_HEIGHT_BASE`. **`dialog_host`** is THE way to host one: `dialog_host(window, Some((card, on_dismiss)), pane_left)` while a dialog is open and `dialog_host(window, None, pane_left)` when not — the window is always the first layer of one stack, so opening and closing a dialog leaves the page's scroll offsets, field focus and cursors alone (a host that swaps `window` for `dialog_layer(window, ..)` changes the tree's shape and resets them). Open, it lays the dim layer across all of the window (a press sends the dismiss message) and the card centred on the pane that starts `pane_left` in, both `opaque`, so nothing beneath is pressed, hovered or scrolled; the page is deaf to keyboard and input-method events and shows none of its own overlays (an open dropdown comes back when the dialog closes). Tab traversal is the host's to keep inside the dialog. `dialog_layer` is its open half. **`dialog_key`** (returns a `DialogKey`: `Cancel` for Escape, `Confirm` for Enter) reads named keys only, never a typed character. **`PickerChoice`** and **`picker_list`**: a list of choices (an optional 22 mark, a name, a dim hint; `selected` takes the selection fill; `on_double_click` is the verb) in a list of one fixed height (320) that scrolls inside the card — only the rows in view are drawn, however many there are; every row is still built and laid out. The picker's hairlines span the list. A list of rows and a body (or two lists) are 24 apart. `Debug` for `FormDialog` prints the title, the number of parts and whether the verb can be pressed; `Debug` for `PickerChoice` prints its label and hint and whether it is chosen — never a message or an element. `dialog_host` makes the page under the dim layer deaf to keyboard and input-method events, so typing never reaches a field behind a dialog; a field inside takes no `on_submit` (Enter is the host's, through `dialog_key` and `confirm_message`); a host passes the theme's own font scale to `view` |
| Time | `countdown_ring`, with `remaining_fraction` |
| Progress | `progress_line` (with `progress_line_style`): a thin bar in the foreground colour on the `row` step, never the accent; drawn only when there is an honest fraction. `stacked_bar`: one bar split into parts by fraction, each in a theme role's colour (never the accent), the rest the empty track — where something went (the process manager's CPU time by kind and memory by use) |
| Input | `wheel_zoom` (with `WheelZoom`, `steps_from_pixels`, `PIXELS_PER_STEP`): Ctrl+wheel over what it wraps is a zoom step, taken before the scrollable inside can scroll with it; a plain wheel passes through. A touchpad's pixels are added up into whole steps — Files' listing. `marquee` (with `Marquee`, `band_rect`, `edge_scroll`): a rubber band across empty space around what it wraps — it starts only on a press its content did not take, asks the layout which tagged containers it meets (through the scroll), anchors to the scrolled content, scrolls near an edge, and draws in the accent; a click that never became a band is `on_clear` — Files' listing |
| Dragging | `drag_card` (with `DragCard`): the card under the pointer — the first name, a stacked pile and an accent count for more than one, a `+` in the success colour while Ctrl copies — drawn `lift` of the way picked up, so easing `lift` is the pick-up and the put-down (Files' in-window drag). `drop_target_style` (with `DropLook`): a target under a drag, outlined in the foreground colour where a hover has none, and filling from the left as the wait before it opens runs out (Files' spring-loaded folders) |
| Floating | `context_menu`, `menu_overlay`, `MenuRow`: what a right click opens, at the pointer (`pointer`, whose `track` and `last` remember where it is, since `on_right_press` says only that a press happened), placed by `place_menu` from `menu_size` — down and right, flipped off any edge — over a layer that closes it on any other click; `menu_item_style` lights the row under the pointer with the accent, `menu_padding`, `menu_separator_height`, `MENU_WIDTH` and `MENU_SEPARATOR` are its sizes. Files' menus and the process manager's draw with it. `popover_card`: the surface a popover opens on, the context menu's own (see Patterns). `scrim`: a card centred over the window dimmed with `scrim_color` (read from `hyprforge_look::Surfaces::scrim`: the theme's root step at `SCRIM_ALPHA`, which also lives in `hyprforge-look`), a press on the dim layer dismissing it, and nothing beneath reachable — Files' Quick Look |

## Patterns

Not widgets, but decided once:

- **On is filled.** A control that is on right now has a fill. Off or
  disabled has none and dims its mark. It never disappears, because a
  vanishing button reflows the row under the pointer.
- **Purple means selected.** Nothing else takes the accent. A mode, a
  hover or a focused field uses an elevation step or the dim text colour.
- **A floating list is the context menu's surface.** `sidebar`, a 1px
  `card_border` outline, `inner_radius`. `suggestions` and the shared
  `context_menu` agree.
- **Progress is not selection.** A bar fills with the foreground colour,
  because iced's default bar takes the palette's primary, which is the
  accent. Unknown progress is said in words ("counting…"), never drawn
  as a bar that fills at an invented rate.
- **Anything more than a switch or a dropdown is a dialog.** A row's own
  control may be a switch, a dropdown or a segmented choice; anything that
  needs typing, several fields, a warning to read, a code to confirm or a
  picker opens a `FormDialog` over the page, titled with what its verb will
  do, never a form that unfolds under the row — the owner's rule of thumb,
  2026-12-02, in his words: "if it's anything more than a toggle or drop down it should prob be a popup". The page behind dims and cannot be pressed; Escape, Cancel and
  a press on the dim layer all cancel and keep nothing, Enter does the verb
  only while it can be pressed; a danger is one plain sentence before the
  verb, an error stays inside the open dialog. `confirm_dialog` is for a
  yes or no, `FormDialog` for everything else. A search field and a single
  short typed value that is a row's whole setting stay in the row.
- **Overlays are opaque.** A click on a panel's own padding must not reach
  the listing beneath it.
- **Check the pixels.** "Do these look the same" is settled by comparing a
  screenshot's pixel against the token, not by reading the code. This is
  how the `web-colors` drift was found (CLAUDE.md).
