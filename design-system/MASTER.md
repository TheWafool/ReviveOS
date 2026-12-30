# ReviveOS look

For people whose PC has let them down before. It should feel like a good tool from a hardware
store: solid, plain, a bit friendly. Dials: variance 4, motion 2, density 5.

## Colors
| Name | Hex | Use |
|---|---|---|
| Teal | `#093A42` | The screen behind everything. Never near-black |
| Ink | `#06181D` | Text screen: the solid sheet that holds the content. Desktop: the darkest strip |
| Panel | `#0A242A` | Desktop: taskbar, menus, windows, with a thin `#1D4E58` edge |
| Raised / Hover | `#123A43` / `#1A4B56` | Desktop: fields and switches / what the mouse or keyboard is on |
| Well | `#0F424B` | Text fields, step list, buttons that are not selected |
| Pulse | `#24849A` | The heartbeat line, small lines |
| Main | `#1CB0C4` | What is selected: a full bar with ink text on it |
| Light | `#78ECF6` | The shine on the logo, keys in the bottom line |
| White | `#F0F6F8` | Text |
| Mist | `#A0BCC0` | Secondary text |
| Amber / Red / Green | `#F0C850` / `#F07070` / `#6ED682` | Warning, failure, done. Nothing else |

## Type
One family: **Atkinson Hyperlegible** (Braille Institute, OFL). *Mono* Medium on the text screen
and in terminals, *Next* in the desktop (Regular for text, SemiBold for titles). No second font.

## Shape
**Text screen:** flat and solid, areas told apart by their fill.
**Desktop:** flat and rounded, after the bubble R. Panels float 8 px from the edges with 16 px corners, windows have 12 px, controls 10 px. One thin edge line and a shadow, no blur, no gradients. The bright Main color is only for what is switched on, the open desktop and the app in use; a hovered or chosen item just gets lighter. Wallpaper: rings growing out of the R.

## Motion
The startup logo, and things that really move. No fades on menus, nothing longer than 150 ms.

## Words
Short, direct, no slogans. A label says what it is; a note appears only if it adds a fact.

## Do
- Fill the screen: content is big and starts at the top left.
- Show real facts (disk names, sizes, what is on them) instead of describing features.
- Mark the selection with a full bar.
- Keep one thing on a page more important than the rest.
- Put the logo top right, the same everywhere.

## Do not
- Spaced-out capital labels above titles.
- Floating cards with thin rounded outlines, or a colored stripe on the left of the selection.
- Near-black backgrounds with glowing accents, gradients, blur.
- A matching little sentence next to every item.
- More than one accent color on a page.
