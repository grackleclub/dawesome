-- expect: 2 ErrorKind::CurveNotFinite { field: "attack_curve", value: NaN, t: 0.0 }
local a = synth.instrument({
	envelope = synth.envelope({
		attack_curve = function(t)
			return t / t
		end,
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
