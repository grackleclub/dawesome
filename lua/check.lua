-- The scene `synth check` bakes one preset in, as its folder's
-- presets are used. Not part of `synth`.

local folder, preset, name = ...

local function played(instrument)
	return synth.scene({ play = { synth.sequence({ steps = { instrument:note(60) } }) } })
end

if folder == "instrument" then
	return played(preset)
elseif folder == "envelope" then
	return played(synth.instrument({ name = name, envelope = preset }))
elseif folder == "wave" then
	return played(synth.instrument({ name = name, oscillator = synth.osc({ waveforms = { preset } }) }))
elseif folder == "slope" then
	return played(synth.instrument({ name = name, envelope = synth.envelope({ attack_curve = preset }) }))
elseif folder == "tuning" then
	return synth.scene({ tuning = preset })
elseif folder == "effect" then
	return synth.scene({ filter = preset })
elseif folder == "keyboard" then
	return synth.scene({ input = { synth.input.keyboard({ layout = preset }) } })
elseif folder == "device" then
	return synth.scene({ input = { synth.input.midi({ device = preset }) } })
end
-- a pattern takes arguments only its scene knows, so it is only loaded
return synth.scene({})
