local lead = daw.instrument({})
local played = daw.input.midi({ device = daw.input.midi.device({ name = "{port}" }) })
played:connect(lead)
return daw.scene({ input = { played } })
