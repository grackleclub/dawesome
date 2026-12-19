-- expect: 2 ErrorKind::CurveNotFinite { field: "attack_curve", value: NaN, t: 0.0 }
local a = daw.instrument({
	envelope = daw.envelope({
		attack_curve = function(t)
			return t / t
		end,
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
