# instruments

Sound sources: an oscillator, an envelope, and how many notes at once. `instruments/lead.lua` is `synth.instrument.lead`.

Build an instrument once; it plays its notes, here a ii-V-I in C:

```lua
local custom = synth.instrument({
	name = "custom", -- shown in reports
	oscillator = synth.osc({
		waveforms = { synth.wave.saw, synth.wave.square, synth.wave.sine },
		slopes = { synth.slope.linear(), synth.slope.exponential(2) }, -- one per transition
		position = 0.25, -- 0 to 1 across waveforms
		position_mod = synth.lfo({ wave = synth.wave.triangle, rate = 2, depth = 0.25 }), -- Hz
	}),
	envelope = synth.envelope({
		attack = 5, -- ms
		attack_curve = synth.slope.exponential(2),
		decay = 120, -- ms
		decay_curve = synth.slope.linear(),
		sustain = 0.6, -- 0 to 1
		release = 300, -- ms
		release_curve = synth.slope.linear(),
	}),
	voice_count = 8, -- notes at once; 1 is mono
})
custom:note(60)

local ii = { custom:notes({ 62, 65, 69, 72 }) } -- Dm7
local V = { custom:notes({ 55, 59, 62, 65 }) } -- G7
local I = { custom:notes({ 60, 64, 67, 71 }) } -- Cmaj7
synth.sequence({ chain = { ii, V, I } })
```

Reports label an instrument by its `name`, else its file here, else its line.
