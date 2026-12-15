-- expect: undefined-field
local lead = synth.instrument({ oscillator = synth.osc({ waveforms = { synth.wave.sien } }) })
return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })
