# Writing an addon

An addon is a folder with two files. It can put widgets on the taskbar and the desktop, open a panel, add
shortcuts, answer in the start menu's search, and work in the background. It is written in Lua 5.4.
This page is complete: everything an addon can do is here.

## In one minute

```
revive addon new counter     makes ~/.local/share/revive/addons/counter with a working example
revive addon on counter      turns it on
```

Then right-click the taskbar, choose "Edit taskbar" and drag the addon's widget onto it, or right-click the
desktop and choose "Add Counter". Open `main.lua` in any editor: **every time you save, the addon starts again
with the change.** A mistake shows in Control Center > Addons, with the line it is on.

```
revive addon check counter   runs it once and prints what it would show, or the mistake
revive addon list            all addons on this PC
revive addon off counter     turns it off
revive addon docs            prints this page
```

`revive addon check` needs no desktop, so an AI agent can write an addon, check it and fix it on its own.

## The two files

`addon.conf` says what it is:

```
name = Counter
about = Counts how often you clicked it
icon = list-add
needs =
```

| Line | Meaning |
|---|---|
| `name` | Shown to people. Required |
| `about` | A few words on what it does |
| `icon` | An icon name, see [Icons](#icons) |
| `needs` | What it may use besides drawing: `web`, `run`, `files`, with commas between. Leave it empty if it needs nothing. Users see this list |

`main.lua` is the program:

```lua
local count = load "count" or 0

widget {
  name = "Counter",
  view = function()
    return row { icon "list-add", text(count) }
  end,
  press = function()
    count = count + 1
    save("count", count)
  end,
}
```

**You never update the screen yourself.** After anything happens (a click, a timer, an answer from the web), the
desktop calls `view` and `panel` again and shows what they return. Change your variables, that is all.

The folder's name has only small letters, digits and `-`. The addon can hold more files, such as pictures.

## Widgets

```lua
widget {
  name = "Weather",                -- needed if the addon has more than one widget
  about = "The weather outside",   -- optional
  icon = "weather-few-clouds",     -- optional
  view = function() ... end,       -- what the taskbar shows. Required
  panel = function() ... end,      -- optional: opens when the widget is clicked. On the desktop it is always open
  press = function() ... end,      -- optional: what a click does, if there is no panel
  every = 60, update = function() ... end,  -- optional: runs at the start and then every 60 seconds
}
```

An addon can have several. Keep `view` small: the taskbar has room for an icon and a word or two.

## What can be shown

Each word makes one thing. With only one value you can write it without the braces: `text "Hi"`, `icon "folder"`.
`false` and `nil` in a list are left out, so `n > 0 and text(n)` shows the number only when there is one.

| Word | Shows | Options |
|---|---|---|
| `row { ... }` | Things beside each other | `gap` |
| `column { ... }` | Things below each other | `gap` |
| `text { "Hi" }` | Text. Long text wraps | `size = "small"`, `"title"` or `"big"`, `bold = true`, `color` |
| `icon { "folder" }` | An icon | `size` in pixels, usually 20 |
| `image { "cat.png" }` | A picture from the addon's folder, a full path or a web address | `wide`, `high` in pixels |
| `button { "Go", press = f }` | A button | `icon`, `main = true` for the important one, `name` for screen readers if it only has an icon |
| `field { "Search", enter = f }` | A text field. The text is its hint | `enter = function(text)` on Enter, `change = function(text)` on every letter, `value` |
| `switch { "Sound", on = x, change = f }` | A switch | `change = function(on)` |
| `slider { "Volume", value = 5, change = f }` | A slider | `from`, `to`, `unit`, `change = function(value)` |
| `bar { 0.4 }` | A bar, filled from 0 to 1 | `wide`, `color` |
| `graph { 1, 5, 3 }` | Small columns, one for each number | `top` (the highest value), `wide`, `high`, `color` |
| `space()` | Empty space that pushes things apart in a row | |
| `line()` | A thin line | |

`color` is `"soft"`, `"main"` or `"warn"`. There are no other colors: this way every addon fits every look.
`fill = true` makes something take all the width it can get in a row.

A list is made in a loop:

```lua
local all = column { text { "To do", size = "title" } }
for _, it in ipairs(list) do
  all[#all + 1] = text(it.what)
end
return all
```

## Doing things

| Function | What it does |
|---|---|
| `every(seconds, f)` | Runs `f` again and again |
| `after(seconds, f)` | Runs `f` once, later |
| `notify(title, text)` | Shows a message |
| `shortcut("Super+Shift+T", f)` | Runs `f` when the keys are pressed. The user can change the keys |
| `search(f)` | Adds results to the start menu, see below |
| `copy(text)` | Puts text on the clipboard |
| `open(address)` | Opens a web address in the browser |
| `save(name, value)` | Keeps a value: text, a number, true or false, or a table of these. Up to 8 MB in total |
| `load(name)` | Gets it back, also after a restart. `nil` if nothing was saved |
| `get(key)` | One of the addon's settings, see below |
| `json.encode(value)`, `json.decode(text)` | To and from JSON. `decode` returns `nil` and the reason if the text is not JSON |
| `print(...)` | Writes to the addon's log in Control Center |

Lua's own `string`, `table`, `math`, `utf8` and `os.time`, `os.date`, `os.clock`, `os.difftime` are there too.
`io`, `require`, `package`, `dofile` and the rest of `os` are not.

### Search

`f` gets what was typed and returns a list, or nothing:

```lua
search(function(words)
  local n = tonumber(words:match "^timer (%d+)$")
  if n then
    return { { title = "Start a timer of " .. n .. " minutes", icon = "chronometer", press = function() start(n) end } }
  end
end)
```

## Settings

Settings appear in Control Center > Addons. `get` returns what the user chose, or the usual value.

```lua
settings {
  { key = "city", name = "City", kind = "text", usual = "Seattle" },
  { key = "sound", name = "Play a sound", kind = "switch", usual = true },
  { key = "size", name = "Rows", kind = "slider", from = 1, to = 10, unit = " rows", usual = 5 },
  { key = "unit", name = "Temperature in", kind = "choice", usual = "f", choices = { { "f", "°F" }, { "c", "°C" } } },
}
local city = get "city"
```

When the user changes one, the next `view` sees the new value. Use `get` where you need the value; do not
keep it in a variable at the top.

## With `needs`

**`needs = web`**

```lua
web("https://example.com/data.json", function(body, status)
  if not body then return end           -- no connection: `status` is the reason, as text
  local data = json.decode(body)
end)

web({ url = "https://example.com", method = "POST", headers = { ["Content-Type"] = "application/json" },
      body = json.encode { a = 1 } }, function(body, status) end)
```

An answer may take 20 seconds and be 4 MB long. `status` is the number the server sends, such as 200 or 404.

**`needs = run`**

```lua
run({ "uname", "-r" }, function(output, code)
  if output then version = output end   -- nil if the program could not be started
end)
```

The program and its arguments are separate texts; there is no shell in between. Use `{ "sh", "-c", "..." }` if
you want one, but never put text from the web or from other people into it.

**`needs = files`**

```lua
local text, problem = files.read "~/notes.txt"
local good, problem = files.write("~/notes.txt", "Hello")
for _, name in ipairs(files.list "~/Documents") do ... end
```

`~/` is the user's home folder. Anything else belongs to the addon's own folder.

`web` and `run` do not stop the addon while they work. Up to 8 of them can be busy at once.

## Limits

An addon runs in a process of its own and **can never freeze the desktop**:

- One call may take 2 seconds. An endless loop is ended with a message.
- It gets 64 MB of memory.
- After it crashed 4 times it stays off until the next login.
- At most 100 timers. A timer runs every 0.1 seconds at most.

A battery lasts longer with fewer timers: ask the web every 30 minutes, not every minute.

## Icons

All names of the Breeze icon set work, which most Linux icon sets share: `folder`, `document-edit`, `list-add`,
`edit-delete`, `view-refresh`, `media-playback-start`, `weather-clear`, `chronometer`, `battery-full`,
`network-wireless`, `mail-unread`, `view-calendar`, `view-task`, `system-search`, `configure`, `help-about`.
A name that does not exist shows nothing. All of them are in
`/run/current-system/sw/share/icons/breeze-dark`.

## Examples to read

`/run/current-system/desktop/addons` holds the ones that come with the system. Copy one to
`~/.local/share/revive/addons` to change it: yours is used instead of the original.

- `timer`: a countdown with a panel, a shortcut, a search result and a setting
- `todo`: a list that is kept, with switches, buttons and a field
- `weather`: asks the web, shows pictures and a forecast

## For AI agents

1. `revive addon new NAME`, then write both files. Use only what is on this page.
2. `revive addon check NAME` until it prints what you expect. A mistake comes with its line number.
3. `revive addon on NAME`. Tell the user to add the widget with "Edit taskbar".

Common mistakes: `io.open` or `os.execute` (use `files` and `run`), forgetting `needs`, returning a plain text
from `view` instead of `text "..."`, and calling something to draw again (there is nothing to call).

## Sharing one

Send the folder. Others put it into `~/.local/share/revive/addons` and turn it on in Control Center > Addons. Only
use addons from people you trust if `needs` has `run` or `files`: those can do whatever you can do.
