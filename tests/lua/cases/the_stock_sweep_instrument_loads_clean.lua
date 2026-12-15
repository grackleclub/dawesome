local keys = synth.input.keyboard()
keys:connect(synth.instruments.sweep)
return synth.scene({ input = { keys } })
