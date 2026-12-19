-- expect: 3 ErrorKind::CurveUncalled { field: "attack_curve" }
-- the mistake is the missing (): the constructor is sampled as if it were the curve
local a = daw.instrument({
	envelope = daw.envelope({ attack = 10, attack_curve = daw.slope.exponential }),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
