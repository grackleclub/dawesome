local lead = daw.instrument({})
local played = daw.input.midi({ device = daw.input.midi.device({ name = "{port}" }), channel = 2 })
played:connect(lead)
return daw.scene({ input = { played } })
