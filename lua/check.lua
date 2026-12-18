-- The scene `synth check` bakes one value file in, as its folder's
-- values are used. Not part of `synth`.

local folder, value, name = ...

local function played(instrument)
	return synth.scene({ play = { synth.sequence({ steps = { instrument:note(60) } }) } })
end

if folder == "instrument" then
	return played(value)
elseif folder == "envelope" then
	return played(synth.instrument({ name = name, envelope = value }))
elseif folder == "wave" then
	return played(synth.instrument({ name = name, oscillator = synth.osc({ waveforms = { value } }) }))
elseif folder == "slope" then
	return played(synth.instrument({ name = name, envelope = synth.envelope({ attack_curve = value }) }))
elseif folder == "tuning" then
	return synth.scene({ tuning = value })
elseif folder == "effect" then
	return synth.scene({ filter = value })
elseif folder == "keyboard" then
	return synth.scene({ input = { synth.input.keyboard({ layout = value }) } })
elseif folder == "device" then
	return synth.scene({ input = { synth.input.midi({ device = value }) } })
end
-- a pattern takes arguments only its scene knows, so it is only loaded
return synth.scene({})
