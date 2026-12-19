local a = daw.instrument({})
return daw.scene({
	bpm = 60,
	play = {
		daw.sequence({
			chain = daw.sequence.list(function(add)
				local x = daw.sequence.list(function(add)
					for _ = 1, 3 do
						add(a:note(60))
						add(daw.rest, {})
					end
				end)
				for _ = 1, 2 do
					add(x)
				end
			end),
		}),
	},
})
