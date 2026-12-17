-- expect: 10 LowPeak { wave: None, .. }
-- expect: 7 CutoffBelow { cutoff: 5.0, floor: 10.0 }
local quiet = function(phase)
	return 0.2 * math.sin(phase * 2 * math.pi)
end
return synth.scene({
	filter = synth.filter.lowpass({ cutoff = 5 }),
	play = {
		synth.sequence({
			steps = { synth.instrument({ oscillator = synth.osc({ waveforms = { quiet } }) }):note(60) },
		}),
	},
})
