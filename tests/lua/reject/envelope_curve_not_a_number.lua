-- expect: 2 ErrorKind::CurveType { field: "release_curve", got: "string" }
local a = synth.instrument({
	envelope = synth.envelope({
		release_curve = function()
			return "slowly"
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
