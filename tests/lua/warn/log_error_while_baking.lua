-- expect: 6 Log { severity: Error, message: "phase" }
local logged = false
local function wave(phase)
	if not logged then
		logged = true
		synth.log.error("phase", { phase = phase })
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
