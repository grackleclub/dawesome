-- 0 to 1 and back: a note starts on the first waveform
local function rise_and_fall(phase)
	return (1 - math.cos(2 * math.pi * phase)) / 2
end

return synth.instrument({
	name = "morph",
	oscillator = synth.osc({
		waveforms = { synth.wave.saw, synth.wave.sine },
		position = 0,
		position_mod = synth.lfo({ wave = rise_and_fall, rate = 1 / 0.6, depth = 1 }),
	}),
	envelope = synth.envelope({ attack = 10, release = 400 }),
})
