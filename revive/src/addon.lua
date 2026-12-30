-- The words an addon can use to describe what is shown. Each makes a table with its kind.
for _, kind in ipairs { "row", "column", "text", "icon", "image", "button", "field", "switch",
  "slider", "bar", "graph", "space", "line" } do
  _G[kind] = function(t)
    if type(t) ~= "table" then t = { t } end
    t.kind = kind
    return t
  end
end
