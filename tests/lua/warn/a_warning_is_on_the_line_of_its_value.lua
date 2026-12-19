-- expect: 7 LowPeak { wave: None, .. }
-- expect: 8 ReleaseZero
local quiet = function(phase)
	return 0.2 * math.sin(phase * 2 * math.pi)
end
local lead = daw.instrument({
	oscillator = daw.osc({ waveforms = { quiet } }),
	envelope = daw.envelope({ release = 0 }),
})
return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })
