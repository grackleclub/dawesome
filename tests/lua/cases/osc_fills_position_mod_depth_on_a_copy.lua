local lfo = synth.lfo({ rate = 0.5 })
local osc = synth.osc({
	waveforms = { require("waves.sine"), require("waves.saw") },
	position_mod = lfo,
})
assert(lfo.depth == nil, "osc wrote depth onto the scene's own lfo")
local a = synth.instrument({
	oscillator = osc,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
