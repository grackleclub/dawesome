-- expect: 10 ErrorKind::CurveNotFinite { field: "decay_curve", value: NaN, t: 0.0 }
local nan = daw.envelope({
	decay_curve = function(t)
		return t / t
	end,
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { daw.instrument({ envelope = nan }):note(60) },
		}),
	},
})
