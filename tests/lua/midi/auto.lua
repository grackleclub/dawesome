local lead = synth.instrument({})
local played = synth.input.midi()
played:connect(lead)
return synth.scene({ input = { played } })
