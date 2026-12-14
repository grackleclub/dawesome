local lead = synth.instrument({})
local played = synth.input.midi({ device = synth.input.midi.device({ name = "{port}" }), channel = 2 })
played:connect(lead)
return synth.scene({ input = { played } })
