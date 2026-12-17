-- expect: 3 ErrorKind::CurveUncalled { field: "attack_curve" }
-- the mistake is the missing (): the constructor is sampled as if it were the curve
local a = synth.instrument({
	envelope = synth.envelope({ attack = 10, attack_curve = synth.slope.exponential }),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
