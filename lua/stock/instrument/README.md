# instrument

Playable sound sources: oscillator, envelope, notes. `instrument/lead.lua` is `daw.instrument.lead`.

Build an instrument once; it plays its notes, here a ii-V-I in C:

```lua
local custom = daw.instrument({
	name = "custom", -- shown in reports
	oscillator = daw.osc({
		waveforms = { daw.wave.saw, daw.wave.square, daw.wave.sine },
		slopes = { daw.slope.linear, daw.slope.exponential(2) }, -- one per transition
		position = 0.25, -- 0 to 1 across waveforms
		position_mod = daw.lfo({ wave = daw.wave.triangle, rate = 2, depth = 0.25 }), -- Hz
	}),
	envelope = daw.envelope({
		attack = 5, -- ms
		attack_curve = daw.slope.exponential(2),
		decay = 120, -- ms
		decay_curve = daw.slope.linear,
		sustain = 0.6, -- 0 to 1
		release = 300, -- ms
		release_curve = daw.slope.linear,
	}),
	voice_count = 8, -- notes at once; 1 is mono
})
custom:note(60)

local ii = { custom:notes({ 62, 65, 69, 72 }) } -- Dm7
local V = { custom:notes({ 55, 59, 62, 65 }) } -- G7
local I = { custom:notes({ 60, 64, 67, 71 }) } -- Cmaj7
daw.sequence({ chain = { ii, V, I } })
```

Reports label an instrument by its `name`, else its file here, else its line.
