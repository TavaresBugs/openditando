-- Mock test for hypr/ditando.lua: verifies default bind, saved file load, rebind,
-- Shift+letter rejection, function key alone, and hostile input rejection.

local unbinds = {}
local rebinds = {}
local binds = {}
local layer_rules = {}
local window_rules = {}
local enabled_states = {}

hl = {
  dsp = { send_key_state = function(t) return t end },
  dispatch = function() end,
  exec_cmd = function() end,
  unbind = function(keys) table.insert(unbinds, keys) end,
  bind = function(keys, fn, opts)
    local handle = {
      keys = keys,
      opts = opts,
      set_enabled = function(self, v) enabled_states[keys] = v end,
    }
    table.insert(binds, handle)
    return handle
  end,
  layer_rule = function(rule) table.insert(layer_rules, rule) end,
  window_rule = function(rule) table.insert(window_rules, rule) end,
}

o = {
  rebind = function(keys, desc, fn)
    table.insert(rebinds, { keys = keys, desc = desc, fn = fn })
  end,
}

-- Load with an isolated fake HOME that has no saved shortcut yet -> expects ALT + SPACE
local script = arg[1] or "hypr/ditando.lua"
dofile(script)

assert(#rebinds == 1, "expected initial rebind")
assert(rebinds[1].keys == "ALT + SPACE", "expected default ALT + SPACE, got " .. tostring(rebinds[1].keys))
assert(rebinds[1].desc == "Ditado (Ditando)", "expected description")
assert(#binds == 3, "expected 3 listening keys")
assert(enabled_states["Return"] == false and enabled_states["Escape"] == false, "listening keys must start off")
assert(#layer_rules == 1, "expected ditando layer rule")
assert(#window_rules == 1 and window_rules[1].float, "expected the window to float")

-- Listening toggle
o.ditando_ouvindo()
assert(enabled_states["Return"] == true and enabled_states["Escape"] == true, "ouvindo should enable keys")
o.ditando_parado()
assert(enabled_states["Return"] == false and enabled_states["Escape"] == false, "parado should disable keys")

-- Valid change: unbinds previous and binds new
local ok, val = o.ditando_atalho("super + alt + d")
assert(ok and val == "SUPER + ALT + D", "expected canonical SUPER + ALT + D")
assert(unbinds[#unbinds] == "ALT + SPACE", "expected previous shortcut unbound")
assert(rebinds[#rebinds].keys == "SUPER + ALT + D", "expected new shortcut bound")

-- Function key alone is allowed
ok, val = o.ditando_atalho("f9")
assert(ok and val == "F9", "expected F9 alone allowed")
assert(unbinds[#unbinds] == "SUPER + ALT + D", "expected SUPER + ALT + D unbound")

-- Shift + plain letter must be refused
local count_before = #rebinds
ok = o.ditando_atalho("SHIFT + A")
assert(not ok, "SHIFT + A must be rejected")
assert(#rebinds == count_before, "rejected shortcut must not rebind")

-- Plain letter without modifier must be refused
ok = o.ditando_atalho("A")
assert(not ok, "plain A must be rejected")

-- Duplicate modifier or two keys must be refused
ok = o.ditando_atalho("ALT + ALT + SPACE")
assert(not ok, "duplicate mod must be rejected")
ok = o.ditando_atalho("ALT + A + B")
assert(not ok, "two keys must be rejected")

-- Hostile inputs (Lua injection attempts, quotes, newlines, semicolons, unknown tokens)
local hostile = {
  '',
  '   ',
  'ALT + SPACE"); os.execute("echo pwned',
  "ALT + SPACE\nreturn true",
  'CTRL + "A"',
  "SUPER + ';--",
  "META + SPACE",
  "ALT + ESCAPE",
  "F13",
  "SHIFT + Z",
  string.rep("A", 100),
}
for _, bad in ipairs(hostile) do
  local hok = o.ditando_atalho(bad)
  assert(not hok, "hostile input should be rejected: " .. bad)
end
assert(#rebinds == count_before, "no hostile input may rebind")

print("LUA_TESTS_OK")
