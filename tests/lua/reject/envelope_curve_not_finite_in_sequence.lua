-- expect: instrument `{file}:11`: envelope.decay_curve returned NaN at t = 0; must be a number from 0 to 1
-- expect-variant: ErrorKind::CurveNotFinite { field: "decay_curve", t: 0.0, .. }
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
