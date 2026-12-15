-- expect: log(error) 6 phase phase=0
local logged = false
local function wave(phase)
	if not logged then
		logged = true
		synth.log.error("phase", { phase = phase })
	end
	return require("waves.sine")(phase)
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
