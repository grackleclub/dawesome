-- expect: 2 ErrorKind::CurveType { field: "release_curve", got: "string" }
local a = daw.instrument({
	envelope = daw.envelope({
		release_curve = function()
			return "slowly"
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
