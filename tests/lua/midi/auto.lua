local lead = daw.instrument({})
local played = daw.input.midi()
played:connect(lead)
return daw.scene({ input = { played } })
