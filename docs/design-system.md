# Design system

Source of truth in code: `crates/lawyerx/src/theme.rs`.

## Identity

**Graphite and one yellow.** Surfaces are neutral graphite (dark) or warm paper (light). The only
colour is legal-pad yellow, `#F2C230`. It marks exactly one thing at a time: what you are acting
on (the selection, the primary action, keyboard focus). The screenshot is always the loudest thing
on screen; the interface never competes with it.

**The mark** is a capture frame reduced to two corners: a heavy yellow L at bottom-left and a light
corner at top-right, on a graphite tile. It is drawn in code (`logo.rs`) and is exact from 16 px up.

**Voice.** Labels are short verbs and nouns: "Capture region", "Copy", "Save". Sentence case. No
exclamation marks, no "successfully". Numbers and keys are set in the monospace face.

## Colour

| Token | Dark | Light | Use |
|---|---|---|---|
| `bg0` | `#0E0F11` | `#FBFBFA` | Window background |
| `bg1` | `#16181B` | `#F3F3F1` | Panels, cards, floating surfaces |
| `bg2` | `#1F2226` | `#EAEAE7` | Resting controls, hover on rows |
| `bg3` | `#2A2E33` | `#DFDFDB` | Hovered and pressed controls, key caps |
| `line` | `#262A2F` | `#E2E2DE` | Dividers |
| `line_strong` | `#3A3F46` | `#C9C9C4` | Control outlines |
| `text` | `#ECEDEE` | `#17181A` | Primary text |
| `dim` | `#9BA1A9` | `#5D636B` | Secondary text |
| `faint` | `#6B727B` | `#8B9199` | Placeholders, disabled |
| `accent` | `#F2C230` | `#F2C230` | Accent fills |
| `on_accent` | `#171408` | `#171408` | Text on an accent fill |
| `accent_ink` | `#F2C230` | `#8F6B00` | Accent as text or thin line on the background |
| `danger` | `#E5534B` | `#C93A33` | Destructive actions, errors |
| `ok` | `#3FB97F` | `#1E8E5A` | Confirmation |

Rules: no gradients, no glow, no translucent "glass". Shadows only under floating surfaces.

## Type

The operating system's interface font (Segoe UI Variable on Windows) and monospace font
(Cascadia Mono). Two weights only: regular 400 and semibold 600.

| Role | Size | Weight |
|---|---|---|
| Heading | 18 | semibold |
| Body, buttons | 13 | regular |
| Small, captions | 11.5 | regular |
| Monospace (sizes, colours, keys, paths) | 12 | regular |

## Space and shape

4-point grid: 4, 8, 12, 16, 24. Controls are 28 high. Corner radius 6 for controls, 10 for floating
surfaces, 4 for key caps and badges. Lines are 1 px.

## Icons

Lucide, as a font. 16 px beside 13 px text. One icon per action, always the same one.

## Motion

80 ms, ease-out, opacity and position only. Nothing animates on the capture path: the overlay
appears and disappears in a single frame. Motion never delays input.

## Interaction rules

1. The common action needs no decision. One key, one drag, done.
2. Controls appear where the attention already is: beside the selection, beside the pointer.
3. Every action has a key, and the key is shown next to the action.
4. Escape always goes back one step; a second Escape leaves.
5. Advanced options live one level down, never on the default surface.
6. State is visible without text where possible: the yellow outline is the selection.

## Capture overlay

- Frozen frame at full brightness inside the active rectangle, 44% black elsewhere.
- Active rectangle outlined in accent: 1 px while hovering a snap target, 1.5 px while dragging.
- Size badge: monospace `W × H` on near-black, radius 4, above the top-left corner (inside when
  there is no room above).
- Magnifier: 15 x 15 source pixels, centre pixel ringed in accent, with a colour swatch, hex value
  and pointer coordinates below. Flips sides near screen edges. Cell size snaps to whole physical
  pixels so the grid is exact.
- Guides: 1 px white at 18% through the pointer, across every monitor.
- Hint bar: key caps and labels, bottom centre of the monitor that has the pointer.
