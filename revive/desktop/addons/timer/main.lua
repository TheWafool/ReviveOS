-- A countdown. Super+Shift+T starts or stops the last one again.
settings {
  { key = "usual", name = "Usual time", kind = "slider", from = 1, to = 60, unit = " min", usual = 10 },
}

local ends, left -- when it is over, or how much was left when it was stopped

local function start(minutes)
  ends, left = os.time() + minutes * 60, nil
end

local function toggle()
  if ends then
    left, ends = ends - os.time(), nil
  elseif left then
    ends, left = os.time() + left, nil
  else
    start(get "usual")
  end
end

local function clock()
  local s = ends and math.max(0, ends - os.time()) or left or get "usual" * 60
  return ("%d:%02d"):format(s // 60, s % 60)
end

every(1, function()
  if ends and os.time() >= ends then
    ends = nil
    notify("Time is up", "The timer is over.")
  end
end)

shortcut("Super+Shift+T", toggle)

search(function(words)
  local n = tonumber(words:match "^timer (%d+)$")
  if n then
    return { { title = "Start a timer of " .. n .. " minutes", icon = "chronometer", press = function() start(n) end } }
  end
end)

widget {
  name = "Timer",
  icon = "chronometer",
  view = function()
    return row { icon "chronometer", (ends or left) and text(clock()) }
  end,
  panel = function()
    return column {
      text { clock(), size = "big" },
      row {
        button { ends and "Stop" or "Start", main = true, press = toggle },
        button { "Back to the start", press = function() ends, left = nil, nil end },
      },
      row {
        button { "5 min", press = function() start(5) end },
        button { "10 min", press = function() start(10) end },
        button { "25 min", press = function() start(25) end },
      },
    }
  end,
}
