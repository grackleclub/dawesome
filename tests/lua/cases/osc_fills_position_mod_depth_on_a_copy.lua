local lfo = daw.lfo({ rate = 0.5 })
local osc = daw.osc({
	waveforms = { daw.wave.sine, daw.wave.saw },
	position_mod = lfo,
})
assert(lfo.depth == nil, "osc wrote depth onto the scene's own lfo")
local a = daw.instrument({
	oscillator = osc,
})
return daw.scene({
	play = { daw.sequence({ steps = { a:note(60) } }) },
})
