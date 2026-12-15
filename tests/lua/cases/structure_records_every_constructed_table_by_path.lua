local tri = synth.instrument({
	oscillator = synth.osc({ waveforms = { synth.wave.triangle } }),
	envelope = synth.envelope({}),
})
local lead = synth.sequence({
	steps = { tri:note(60), tri:note(62) },
})
return synth.scene({ play = { lead } })
