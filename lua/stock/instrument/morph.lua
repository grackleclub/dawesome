-- 0 to 1 and back: a note starts on the first waveform
local function rise_and_fall(phase)
	return (1 - math.cos(2 * math.pi * phase)) / 2
end

return daw.instrument({
	name = "morph",
	oscillator = daw.osc({
		waveforms = { daw.wave.saw, daw.wave.sine },
		position = 0,
		position_mod = daw.lfo({ wave = rise_and_fall, rate = 0.4, depth = 1 }),
	}),
	envelope = daw.envelope({ attack = 10, release = 400 }),
})
