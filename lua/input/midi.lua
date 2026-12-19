local construct = require("daw.construct")
local input = require("daw.input.connect")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.MidiOpts
---@field device? daw.Device default `daw.input.midi.device.auto`
---@field channel? integer 1 to 16; omitted takes every channel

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
		return input(made)
	end,
})

return midi
