local construct = require("daw.construct")
local input = require("daw.input.connect")
local resolve = require("daw.input.layout")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("daw.stock")

---@class daw.MidiOpts
---@field device? daw.Device default `daw.input.midi.device.auto`
---@field channel? integer 1 to 16; omitted takes every channel
---@field layout? daw.MidiLayout default layout/piano.lua: each key its own note
---@field key? daw.Key the key a degree layout plays in; omitted, as pressed

-- Which MIDI note each key plays. Read by Rust as `notes`; `degrees` is
-- filled in through the input's key, and a layout with neither plays
-- each key as pressed.
---@class daw.MidiLayout
---@field name string
---@field notes? table<integer, integer> each key's note, whatever the key
---@field degrees? fun(scale: daw.Scale): table<integer, integer> each key's degree of the key
---@field note? integer the note degree 1 plays when the input has no key

-- An input played from a MIDI device. Several inputs on one device
-- share its one open connection.
---@class daw.Midi: daw.MidiOpts, daw.Input

-- A MIDI device, matched by the name it reports.
---@class daw.Device
---@field name string

---@class daw.input.midi.device
---@overload fun(opts: { name: string }): daw.Device
local device = setmetatable({}, {
	__call = function(_, opts)
		return construct("device", site(), opts, {})
	end,
})

-- Every port that is not a system pass-through, such as Linux's
-- `Midi Through` or macOS's `IAC Driver`.
---@type daw.Device
device.auto = setmetatable({}, { kind = "device", at = "built in", constant = "daw.input.midi.device.auto" })

---@class daw.input.midi
---@overload fun(opts?: daw.MidiOpts): daw.Midi
local midi = setmetatable({ device = device }, {
	__call = function(_, opts)
		local made = construct("midi", site(), opts, {})
		-- set here, not as a default, which construct would copy: Rust
		-- knows `auto` by identity
		if made.device == nil then
			made.device = device.auto
		end
		if made.layout == nil then
			made.layout = stock("layout.piano", "the default layout for a MIDI input with no layout")
		end
		made.layout = resolve(made.layout, made.key) or made.layout
		made.key = nil
		return input(made)
	end,
})

return midi
