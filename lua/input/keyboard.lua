local fail = ...

local construct = require("daw.construct")
local input = require("daw.input.connect")

local override -- defined below

-- every key a layout binds besides its notes; one set on the keyboard
-- itself replaces the layout's
local controls = {
	"stop",
	"scope",
	"scroll_up",
	"scroll_down",
	"page_up",
	"page_down",
	"scroll_top",
	"scroll_end",
	"quit",
	"quit_now",
	"octave_up",
	"octave_down",
	"help",
}

-- The keys of NORMAL mode, as a layout's `normal` holds them. A layout or
-- keyboard names only the ones it changes. They never clash with note keys,
-- since a note key only plays in INSTRUMENT.
local normal_defaults = {
	left = { "h", "left" },
	down = { "j", "down" },
	up = { "k", "up" },
	right = { "l", "right" },
	instrument = { "i" },
	scope = { "o" },
	spectrum = { "s" },
	gain = { "g" },
	tuner = { "t" },
	debug = { "d" },
	rows = { "1", "2", "3", "4", "5", "6", "7", "8", "9" },
}

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("daw.stock")

---@class daw.input.keyboard
---@overload fun(opts?: daw.KeyboardOpts): daw.Keyboard
local keyboard = setmetatable({}, {
	__call = function(_, opts)
		-- copied by construct, as every default is
		local with = {}
		for key, value in pairs(require("daw.defaults").keyboard) do
			with[key] = value
		end
		if opts == nil or opts.layout == nil then
			with.layout = stock("keyboard.qwerty", "the default layout for a keyboard with no layout")
		end
		local made = construct("keyboard", site(), opts, with)
		-- the options the scene set, whose bindings beat defaults; a layout
		-- it passes sets that layout's keys
		local set = {}
		for key in pairs(opts or {}) do
			set[key] = true
		end
		if set.layout then
			for _, key in ipairs(controls) do
				set[key] = true
			end
			for key in pairs(normal_defaults) do
				set["normal." .. key] = true
			end
		end
		-- a `normal` the keyboard writes sets each key it names
		if type(opts) == "table" and type(opts.normal) == "table" then
			for key in pairs(opts.normal) do
				set["normal." .. tostring(key)] = true
			end
		end
		getmetatable(made).set = set
		return input(override(made))
	end,
})

-- Physical rows of a character keyboard, bottom to top, each in its plain
-- and shifted forms. Every template lines its rows up on the same keys, so
-- one position plays the same note whatever the layout. `anchor` is the key
-- in the home row's first position.
--
-- The octave and help keys are the layout's own, so none of them falls in
-- its note rows.
---@class daw.Template
---@field name string
---@field anchor string
---@field rows string[]
---@field shifted string[]
---@field stop string[]
---@field scope string[]
---@field scroll_up string[]
---@field scroll_down string[]
---@field page_up string[]
---@field page_down string[]
---@field scroll_top string[]
---@field scroll_end string[]
---@field quit string[]
---@field quit_now string[]
---@field octave_down string[]
---@field octave_up string[]
---@field help string[]

-- The keys of NORMAL mode, which moves focus and toggles monitors. Each is a
-- list of bindings, as a control key is; a missing field takes its default.
---@class daw.Normal
---@field left? string[] move focus left
---@field down? string[] move focus down
---@field up? string[] move focus up
---@field right? string[] move focus right
---@field instrument? string[] enter INSTRUMENT mode
---@field scope? string[] toggle the scope monitor
---@field spectrum? string[] toggle the spectrum monitor
---@field gain? string[] toggle the gain monitor
---@field tuner? string[] toggle the tuner monitor
---@field debug? string[] toggle the debug view
---@field rows? string[] `rows[n]` focuses row n

-- What Rust reads as a keyboard's `layout`: `notes` maps each character to
-- a MIDI note, and every control key is bound here. Rust reads only this
-- table, so a scene may write its own. A key in a control and a note is an
-- error. A binding is a character or a key name; "ctrl-c" names a key
-- pressed with ctrl.
---@class daw.Layout
---@field name string
---@field notes table<string, integer>
---@field stop string[] silence everything; must not be empty
---@field scope string[] next node with a tap, then that node's channels; may be empty
---@field scroll_up string[] scroll the window under the pointer, for now the log, up a line; may be empty
---@field scroll_down string[] scroll it down a line; may be empty
---@field page_up string[] scroll it up a page; may be empty
---@field page_down string[] scroll it down a page; may be empty
---@field scroll_top string[] scroll it to its oldest line; may be empty
---@field scroll_end string[] scroll it to its newest line, following again; may be empty
---@field quit string[] quit after a y/n prompt; quit and quit_now may not both be empty
---@field quit_now string[] quit without asking
---@field octave_up string[]
---@field octave_down string[]
---@field help string[] may be empty
---@field normal? daw.Normal the NORMAL mode keys; unnamed ones take their defaults

-- A fretboard like layout, where each row is a string.
-- Offset represents the semitones between rows.
--   4 (major third):     SP-404 pad grid (nice for macro/numpads or ortholinear)
--   5 (perfect fourth):  bass or guitar (good for character keyboards)
--   7 (perfect fifth):   mandolin or violin (also good for character keyboards)
-- Note is the MIDI note of the template's anchor key, around which all others
-- are derived.
---@class daw.Grid
---@field template daw.Template
---@field offset? integer semitones offset between rows
---@field note? integer MIDI note of the template's anchor key

local grid_defaults = {
	template = false, -- required
	offset = 5, -- semitones offset between rows
	note = 69, -- MIDI A4, on the second string "open"
}

-- The characters of a UTF-8 string. LuaJIT has no utf8 library, and a
-- template row may hold a key outside ASCII.
local function chars(text)
	local out = {}
	for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
		out[#out + 1] = ch
	end
	return out
end

-- A layout from a template laid out as a fretboard, carrying the template's
-- name and control keys. Along a row each key is a semitone up, each row is
-- `offset` above the one below it, and a shifted key is its plain key an
-- octave up. Keys that land outside MIDI's 0 to 127 are left out.
---@param opts? daw.Grid
---@return daw.Layout
function keyboard.grid(opts)
	opts = opts or {}
	for key in pairs(opts) do
		if grid_defaults[key] == nil then
			fail("grid_unknown_field", { field = tostring(key) })
		end
	end
	local template = opts.template
	if type(template) ~= "table" then
		fail("grid_no_template")
	end
	local offset = opts.offset or grid_defaults.offset
	local note = opts.note or grid_defaults.note

	if #template.rows ~= #template.shifted then
		fail("grid_row_count")
	end
	local rows, shifted = {}, {}
	for r = 1, #template.rows do
		rows[r] = chars(template.rows[r])
		shifted[r] = chars(template.shifted[r])
		if #rows[r] ~= #shifted[r] then
			fail("grid_row_length", { row = r })
		end
	end

	-- the anchor fixes the grid, so changing `offset` keeps that key on pitch
	local base
	for r = 1, #rows do
		for c, ch in ipairs(rows[r]) do
			if ch == template.anchor then
				base = note - (r - 1) * offset - (c - 1)
			end
		end
	end
	if base == nil then
		fail("grid_anchor", { anchor = tostring(template.anchor) })
	end

	local notes = {}
	local function put(ch, n)
		if n >= 0 and n <= 127 then
			notes[ch] = n
		end
	end
	for r = 1, #rows do
		for c = 1, #rows[r] do
			local n = base + (r - 1) * offset + (c - 1)
			put(rows[r][c], n)
			put(shifted[r][c], n + 12)
		end
	end
	local layout = { name = template.name, notes = notes }
	for _, key in ipairs(controls) do
		layout[key] = template[key]
	end
	return layout
end

-- A control key set here replaces the layout's. A key bound here that
-- the layout spends on another action is taken from it, with a warning;
-- two actions bound here on one key is an error.
---@class daw.KeyboardOpts
---@field layout? daw.Layout
---@field stop? string[] silence everything; must not be empty
---@field scope? string[] next node with a tap, then that node's channels; may be empty
---@field scroll_up? string[] scroll the window under the pointer up a line; may be empty
---@field scroll_down? string[] scroll it down a line; may be empty
---@field page_up? string[] scroll it up a page; may be empty
---@field page_down? string[] scroll it down a page; may be empty
---@field scroll_top? string[] scroll it to its oldest line; may be empty
---@field scroll_end? string[] scroll it to its newest line, following again; may be empty
---@field quit? string[] quit after a y/n prompt
---@field quit_now? string[] quit without asking
---@field gate? number ms; note length when key release is unreported
---@field autorepeat_threshold? number ms; a press this soon is autorepeat; 0 off
---@field doubletap_threshold? number ms; a second press this soon is a double tap; 0 off
---@field velocity? integer 1 to 127, for every note
---@field octave? integer the octave shift to start at
---@field octave_low? integer octaves octave_down may move from the start
---@field octave_high? integer octaves octave_up may move from the start
---@field octave_up? string[]
---@field octave_down? string[]
---@field help? string[]
---@field normal? daw.Normal NORMAL mode keys to replace one by one; a key spent on another action is taken from it, with a warning
-- layout: keyboard/qwerty.lua when none is given; gate,
-- autorepeat_threshold, doubletap_threshold, velocity, octave, octave_low,
-- octave_high: settings.lua's input.keyboard.*_default

-- A control key on the keyboard replaces the layout's. The layout is
-- copied first, so a shared one such as `require("keyboard.qwerty")` is
-- left alone.
override = function(out)
	local layout
	for _, key in ipairs(controls) do
		-- a layout that is not a table is left for Rust to name
		if out[key] ~= nil and type(out.layout) == "table" then
			if layout == nil then
				layout = {}
				for k, v in pairs(out.layout) do
					layout[k] = v
				end
			end
			layout[key] = out[key]
			out[key] = nil
		end
	end
	-- a layout's `normal`, with the keyboard's over it and the defaults
	-- under, so Rust always reads every key
	if type(out.layout) == "table" then
		local normal = {}
		for _, source in ipairs({ normal_defaults, out.layout.normal or {}, out.normal or {} }) do
			for key, keys in pairs(source) do
				normal[key] = keys
			end
		end
		if layout == nil then
			layout = {}
			for k, v in pairs(out.layout) do
				layout[k] = v
			end
		end
		layout.normal = normal
		out.layout = layout
	end
	out.normal = nil
	return out
end

-- An input played on the computer keyboard.
---@class daw.Keyboard: daw.KeyboardOpts, daw.Input

return keyboard
