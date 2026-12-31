-- OpenDitando: atalho configurável, Enter para escrever e Esc para descartar só enquanto ouve.
-- Carregado por ~/.config/hypr/bindings.lua via `require("ditando")`.

local DEFAULT_SHORTCUT = "ALT + SPACE"

local ALLOWED_MODS = {
  SUPER = 1,
  CTRL = 2,
  ALT = 3,
  SHIFT = 4,
}

local ALLOWED_KEYS = {
  SPACE = true, TAB = true, RETURN = true, BACKSPACE = true, DELETE = true,
  INSERT = true, HOME = true, END = true, PAGE_UP = true, PAGE_DOWN = true,
  UP = true, DOWN = true, LEFT = true, RIGHT = true,
  MINUS = true, EQUAL = true, COMMA = true, PERIOD = true, SLASH = true,
  SEMICOLON = true, APOSTROPHE = true, BRACKETLEFT = true, BRACKETRIGHT = true,
  BACKSLASH = true, GRAVE = true, PRINT = true, PAUSE = true, MENU = true,
}

for byte = string.byte("A"), string.byte("Z") do
  ALLOWED_KEYS[string.char(byte)] = true
end
for byte = string.byte("0"), string.byte("9") do
  ALLOWED_KEYS[string.char(byte)] = true
end
for n = 1, 12 do
  ALLOWED_KEYS["F" .. n] = true
end

local function is_function_key(key)
  return key:match("^F[1-9]$") ~= nil or key:match("^F1[0-2]$") ~= nil
end

local function is_plain_letter(key)
  return key:match("^[A-Z]$") ~= nil
end

local function trim(s)
  return (s:gsub("^%s+", ""):gsub("%s+$", ""))
end

local function validate_shortcut(raw)
  if type(raw) ~= "string" then return nil end
  -- Reject anything outside ASCII letters, digits, underscore, plus and spaces.
  if raw:find("[^%w%s%+_]") then return nil end
  local cleaned = trim(raw)
  if cleaned == "" or #cleaned > 64 then return nil end

  local mods = {}
  local key = nil
  for part in cleaned:gmatch("[^%+]+") do
    local token = trim(part):upper()
    if token == "" then return nil end
    if ALLOWED_MODS[token] then
      if mods[token] then return nil end
      mods[token] = true
    elseif ALLOWED_KEYS[token] then
      if key ~= nil then return nil end
      key = token
    else
      return nil
    end
  end

  if not key then return nil end

  local mod_list = {}
  for _, name in ipairs({ "SUPER", "CTRL", "ALT", "SHIFT" }) do
    if mods[name] then table.insert(mod_list, name) end
  end

  if #mod_list == 0 and not is_function_key(key) then
    return nil
  end
  if #mod_list == 1 and mod_list[1] == "SHIFT" and is_plain_letter(key) then
    return nil
  end

  table.insert(mod_list, key)
  return table.concat(mod_list, " + ")
end

local function read_saved_shortcut()
  local home = os.getenv("HOME")
  if not home or home == "" then return DEFAULT_SHORTCUT end
  local path = home .. "/.config/ditando/shortcut"
  local f = io.open(path, "r")
  if not f then return DEFAULT_SHORTCUT end
  local line = f:read("*l")
  f:close()
  return validate_shortcut(line) or DEFAULT_SHORTCUT
end

o.ditando_tecla = function()
  -- Sem isto o app recebe um Alt sozinho e foca a barra de menu. O Shift (code 50) nao digita nada.
  hl.dispatch(hl.dsp.send_key_state({ mods = "ALT", key = "code:50", state = "down" }))
  hl.dispatch(hl.dsp.send_key_state({ mods = "ALT", key = "code:50", state = "up" }))
  hl.exec_cmd("omarchy-shell ditando toggle")
end

local atalho_atual = nil

o.ditando_atalho = function(keys)
  local valid = validate_shortcut(keys)
  if not valid then return false, "invalid" end
  if atalho_atual then
    hl.unbind(atalho_atual)
  end
  o.rebind(valid, "Ditado (Ditando)", o.ditando_tecla)
  atalho_atual = valid
  return true, valid
end

o.ditando_atalho(read_saved_shortcut())

-- Devolve as teclas ja no aperto: se a barra tiver caido, o Enter e o Esc nao ficam presos.
local function ditando_fim(ordem)
  return function()
    o.ditando_parado()
    hl.exec_cmd("omarchy-shell ditando " .. ordem)
  end
end
o.ditando_escrever = ditando_fim("stop")
o.ditando_descartar = ditando_fim("cancel")
o.ditando_teclas = {
  hl.bind("Return", o.ditando_escrever, { description = "Ditando: escrever o ditado" }),
  hl.bind("KP_Enter", o.ditando_escrever, { description = "Ditando: escrever o ditado" }),
  hl.bind("Escape", o.ditando_descartar, { description = "Ditando: descartar o ditado" }),
}
local function ditando_ligar(sim)
  for _, tecla in ipairs(o.ditando_teclas) do tecla:set_enabled(sim) end
end
o.ditando_ouvindo = function() ditando_ligar(true) end
o.ditando_parado = function() ditando_ligar(false) end
ditando_ligar(false)
-- O balao ja desliza sozinho: sem isto o Hyprland ainda o deixa transparente ao entrar.
hl.layer_rule({ match = { namespace = "^ditando$" }, no_anim = true, animation = "none" })
-- A janela abre solta e no centro, e cabe em tela pequena.
hl.window_rule({
  match = { class = "^openditando$" },
  float = true,
  center = true,
  size = { "min(1100,monitor_w*0.92)", "min(720,monitor_h*0.88)" },
})
