local keys = synth.input.keyboard()
keys:connect(synth.instrument.morph)
return synth.scene({ input = { keys } })
