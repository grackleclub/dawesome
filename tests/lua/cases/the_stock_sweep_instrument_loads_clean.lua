local keys = synth.input.keyboard()
keys:connect(synth.instrument.sweep)
return synth.scene({ input = { keys } })
