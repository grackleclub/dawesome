local construct = require("synth.construct")
local input = require("synth.input.connect")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("synth.site")

---@class synth.MidiOpts
---@field device? synth.Device default `synth.input.midi.device.auto`
---@field channel? integer 1 to 16; omitted takes every channel

-- An input played from a MIDI device. Several inputs on one device
-- share its one open connection.
---@class synth.Midi: synth.MidiOpts, synth.Input

-- A MIDI device, matched by the name it reports.
---@class synth.Device
---@field name string

---@class synth.input.midi.device
---@overload fun(opts: { name: string }): synth.Device
local device = setmetatable({}, {
	__call = function(_, opts)
		return construct("device", site(), opts, {})
	end,
})

-- Every port that is not a system pass-through, such as Linux's
-- `Midi Through` or macOS's `IAC Driver`.
---@type synth.Device
device.auto = setmetatable({}, { kind = "device", at = "built in", constant = "synth.input.midi.device.auto" })

---@class synth.input.midi
---@overload fun(opts?: synth.MidiOpts): synth.Midi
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
