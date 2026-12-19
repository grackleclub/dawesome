-- expect: undefined-field
local lead = daw.instrument({ oscillator = daw.osc({ waveforms = { daw.wave.sien } }) })
return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })
