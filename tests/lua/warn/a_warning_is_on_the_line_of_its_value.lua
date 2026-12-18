-- expect: 7 LowPeak { wave: None, .. }
-- expect: 8 ReleaseZero
local quiet = function(phase)
	return 0.2 * math.sin(phase * 2 * math.pi)
end
local lead = synth.instrument({
	oscillator = synth.osc({ waveforms = { quiet } }),
	envelope = synth.envelope({ release = 0 }),
})
return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })
