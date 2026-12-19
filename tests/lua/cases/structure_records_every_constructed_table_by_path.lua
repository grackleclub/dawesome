local tri = daw.instrument({
	oscillator = daw.osc({ waveforms = { daw.wave.triangle } }),
	envelope = daw.envelope({}),
})
local lead = daw.sequence({
	steps = { tri:note(60), tri:note(62) },
})
return daw.scene({ play = { lead } })
