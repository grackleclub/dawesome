-- Example song file for showcasing composition
-- and validating build output aurally.

-- define the synthesizer; each call builds a new instrument, so keep it in a local
local tri = synth.instrument({
	name = "tri", -- shown in reports
	oscillator = synth.osc({ waveforms = { synth.wave.triangle } }),
	envelope = synth.envelope({
		attack = 100, -- ms
		decay = 150,
		sustain = 0.7,
		release = 50,
	}),
})

-- a plain helper: short notes for the chop
local function short(n)
	return tri:note(n, { duration = 0.4 })
end

-- one step is one grid slot; duration is slots to sound, so >1 holds over
-- "chop" is an arbitrary variable name with musical significance,
-- allowing phrases to be composed by placing them in a chain.
local chop = synth.sequence.list(function(add)
	for _ = 1, 2 do
		add(short(60), synth.rest)
		add(short(60), synth.rest)
	end
end)

-- You know the one. A finishing cliché.
local lick = {
	tri:note(60, { duration = 0.1 }),
	tri:note(62, { duration = 0.2 }),
	tri:note(63),
	tri:note(65),
	tri:note(62, { duration = 0.9 }),
	synth.rest,
	tri:note(58),
	tri:note(60, { duration = 1.0 }),
}

local lead = synth.sequence({
	division = 4, -- subdivisions per beat; 4 = 16th notes, 8 = 32nd notes, etc.

	-- patterns in play order
	chain = synth.sequence.list(function(add)
		for _ = 1, 1 do
			add(chop)
		end
		add(lick)
	end),
})

-- played by hand: the keys send their notes to whatever they connect to
local keys = synth.input.keyboard({
	-- qwerty, qwertz, azerty, dvorak, colemak, or your own
	layout = synth.input.keyboard.qwerty,
	octave_up = { "pageup" }, -- shift up one octave (unset: layout's)
	octave_down = { "pagedown" }, -- shift down one octave (unset: layout's)
	octave = 0, -- starting octave offset (0: layout default)
	octave_low = 3, -- octaves down from start selectable by octave_down
	octave_high = 2, -- octaves up from the start selectable by octave_up
	help = { "?" }, -- show the help screen (unset: layout's)
	stop = { "escape", "backspace" }, -- silence everything (non-empty)
	gate = 300, -- ms; note length when the terminal cannot report key release
	autorepeat_threshold = 60, -- ms; a repeat press this soon is OS autorepeat
	doubletap_threshold = 400, -- ms; a second press this soon is a double tap
	velocity = 90, -- 1 to 127, for every note
})
keys:connect(tri) -- connect again to layer another instrument

-- the whole scene: one tempo, the sequences it plays, and how it is played
return synth.scene({
	bpm = 140,
	play = { lead },
	filter = synth.filter.lowpass({ cutoff = 2000, resonance = 0.3 }), -- on the summed output
	input = { keys },
})
