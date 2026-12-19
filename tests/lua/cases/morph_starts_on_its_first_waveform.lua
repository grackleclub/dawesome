local keys = daw.input.keyboard()
keys:connect(daw.instrument.morph)
return daw.scene({ input = { keys } })
