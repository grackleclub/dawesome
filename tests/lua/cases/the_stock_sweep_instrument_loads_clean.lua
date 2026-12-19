local keys = daw.input.keyboard()
keys:connect(daw.instrument.sweep)
return daw.scene({ input = { keys } })
