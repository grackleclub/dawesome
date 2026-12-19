local steps = {}
for i = 1, 3 do
	steps[i] = daw.instrument({}):note(60)
end
return daw.scene({ play = { daw.sequence({ steps = steps }) } })
