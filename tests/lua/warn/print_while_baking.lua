-- expect: print 6 phase\t0
local printed = false
local function wave(phase)
	if not printed then
		printed = true
		print("phase", phase)
	end
	return synth.wave.sine(phase)
end
local a = synth.instrument({
	oscillator = synth.osc({ waveforms = { wave } }),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
