-- Weather from open-meteo.com, which needs no account.
settings {
  { key = "city", name = "City", kind = "text", usual = "Seattle" },
  { key = "unit", name = "Temperature in", kind = "choice", usual = "fahrenheit",
    choices = { { "fahrenheit", "°F" }, { "celsius", "°C" } } },
}

local now, days, place, problem

-- What the service's numbers mean, as an icon and a word.
local function sky(code)
  if code == 0 then return "weather-clear", "Clear" end
  if code <= 2 then return "weather-few-clouds", "Some clouds" end
  if code == 3 then return "weather-overcast", "Cloudy" end
  if code <= 48 then return "weather-fog", "Fog" end
  if code <= 67 then return "weather-showers", "Rain" end
  if code <= 77 then return "weather-snow", "Snow" end
  if code <= 82 then return "weather-showers", "Showers" end
  if code <= 86 then return "weather-snow", "Snow showers" end
  return "weather-storm", "Thunderstorm"
end

local function degrees(n) return math.floor(n + 0.5) .. "°" end
local function safe(s) return (s:gsub("[^%w]", function(c) return ("%%%02X"):format(c:byte()) end)) end

local function update()
  local city = get "city"
  web("https://geocoding-api.open-meteo.com/v1/search?count=1&name=" .. safe(city), function(body)
    local found = body and json.decode(body)
    local hit = found and found.results and found.results[1]
    if not hit then
      problem = body and ("No place called " .. city) or "No connection"
      return
    end
    web("https://api.open-meteo.com/v1/forecast?timezone=auto&forecast_days=5"
      .. "&current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min"
      .. "&latitude=" .. hit.latitude .. "&longitude=" .. hit.longitude
      .. "&temperature_unit=" .. get "unit", function(body)
      local w = body and json.decode(body)
      if not w or not w.current then problem = "No connection" return end
      now, days, place, problem = w.current, w.daily, hit.name, nil
    end)
  end)
end

widget {
  name = "Weather",
  icon = "weather-few-clouds",
  every = 1800,
  update = update,
  view = function()
    if not now then return icon "weather-none-available" end
    return row { icon((sky(now.weather_code))), text(degrees(now.temperature_2m)) }
  end,
  panel = function()
    if not now then return text(problem or "Asking for the weather...") end
    local list = column {}
    for i, day in ipairs(days.time) do
      local y, m, d = day:match "(%d+)-(%d+)-(%d+)"
      local name = i == 1 and "Today" or os.date("%A", os.time { year = y, month = m, day = d, hour = 12 })
      list[i] = row {
        icon((sky(days.weather_code[i]))), text(name), space(),
        text { degrees(days.temperature_2m_min[i]), color = "soft" }, text(degrees(days.temperature_2m_max[i])),
      }
    end
    local picture, word = sky(now.weather_code)
    return column {
      text { place, size = "title", bold = true },
      row { icon { picture, size = 48 }, text { degrees(now.temperature_2m), size = "big" }, text(word) },
      line(),
      list,
      problem and text { problem, color = "warn" },
    }
  end,
}
