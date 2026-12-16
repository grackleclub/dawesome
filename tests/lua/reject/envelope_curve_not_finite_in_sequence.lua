-- expect: 10 ErrorKind::CurveNotFinite { field: "decay_curve", value: NaN, t: 0.0 }
local nan = synth.envelope({
	decay_curve = function(t)
		return t / t
	end,
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { synth.instrument({ envelope = nan }):note(60) },
		}),
	},
})
