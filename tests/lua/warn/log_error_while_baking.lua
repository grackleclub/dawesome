-- expect: 6 Log { severity: Error, message: "phase" }
local logged = false
local function wave(phase)
	if not logged then
		logged = true
		daw.log.error("phase", { phase = phase })
	end
	return daw.wave.sine(phase)
end
local a = daw.instrument({
	oscillator = daw.osc({ waveforms = { wave } }),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
