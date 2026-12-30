-- A list that is kept between restarts.
local list = load "list" or {}

local function open_ones()
  local n = 0
  for _, it in ipairs(list) do if not it.done then n = n + 1 end end
  return n
end

widget {
  name = "To-do list",
  icon = "view-task",
  view = function()
    local n = open_ones()
    return row { icon "view-task", n > 0 and text(n) }
  end,
  panel = function()
    local all = column { text { "To do", size = "title", bold = true } }
    for i, it in ipairs(list) do
      all[#all + 1] = row {
        switch { it.what, on = it.done, change = function(on) it.done = on save("list", list) end },
        button { icon = "edit-delete", name = "Remove " .. it.what,
          press = function() table.remove(list, i) save("list", list) end },
      }
    end
    all[#all + 1] = field { "Add something", enter = function(what)
      if what ~= "" then
        list[#list + 1] = { what = what, done = false }
        save("list", list)
      end
    end }
    return all
  end,
}
