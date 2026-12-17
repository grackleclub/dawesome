local steps = {}
for i = 1, 3 do
	steps[i] = synth.instrument({}):note(60)
end
return synth.scene({ play = { synth.sequence({ steps = steps }) } })
