# ReviveOS look

For people whose PC has let them down before. It should feel like a good tool from a hardware
store: solid, plain, a bit friendly. Dials: variance 4, motion 2, density 5.

## Colors
| Name | Hex | Use |
|---|---|---|
| Teal | `#093A42` | The screen behind everything. Never near-black |
| Ink | `#06181D` | The solid sheet that holds the content |
| Well | `#0F424B` | Text fields, step list, buttons that are not selected |
| Pulse | `#24849A` | The heartbeat line, small lines |
| Main | `#1CB0C4` | What is selected: a full bar with ink text on it |
| Light | `#78ECF6` | The shine on the logo, keys in the bottom line |
| White | `#F0F6F8` | Text |
| Mist | `#A0BCC0` | Secondary text |
| Amber / Red / Green | `#F0C850` / `#F07070` / `#6ED682` | Warning, failure, done. Nothing else |

This table is for the text screen. The desktop's colors are in `revive/desktop/Theme.qml`.

## Type
Text screen and terminals: **Atkinson Hyperlegible Mono**. Desktop: **Figtree** (Medium for text, SemiBold for titles).

## Text screen: shape
Flat and solid, areas told apart by their fill.

## Desktop: KDE's order, Windows 7's glass (user, 2026-12-30)
The user loves KDE and Windows 7. All artwork is our own: never copy Microsoft's or KDE's pictures.
- **Glass** (`Glass.qml`) for the bar, menus and panels: the softened wallpaper shows through, light falls on the upper part, the edge is a dark line with a bright one inside. Nothing on the screen is really blurred, which keeps it cheap.
- **Lit glass** (`Glow.qml`) only for what is switched on, and for the main button.
- Lists lie on a dark sheet (`paper`) inside the glass, so text stays easy to read. Text fields are white.
- Corners: panels 8 px, controls 5, windows 7. The bar goes edge to edge; floating is a choice.
- The start button is a glass ball with the R. It and its glow stay inside the bar: nothing may be cut off by the edge of the screen. Open apps are panes of glass that light up under the mouse. The close button is red.
- Wallpaper: the glossy R on a heartbeat of light (`tools/art/wallpaper.py`). The login screen shows it softened.

## Motion
The startup logo, things that really move, and light that follows the mouse. Nothing longer than 180 ms.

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
- On the text screen: near-black backgrounds with glowing accents, gradients.
- On the desktop: 3D waves, frosted gray panels, a huge centered clock.
- A matching little sentence next to every item.
- More than one accent color on a page.
