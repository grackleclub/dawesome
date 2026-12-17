local a = synth.instrument({})
return synth.scene({
	bpm = 60,
	play = {
		synth.sequence({
			chain = synth.sequence.list(function(add)
				local x = synth.sequence.list(function(add)
					for _ = 1, 3 do
						add(a:note(60))
						add(synth.rest, {})
					end
				end)
				for _ = 1, 2 do
					add(x)
				end
			end),
		}),
	},
})
