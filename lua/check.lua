-- The scene `dawesome check` bakes one preset in, as its folder's
-- presets are used. Not part of `daw`.

local folder, preset, name = ...

local function played(instrument)
	return daw.scene({ play = { daw.sequence({ steps = { instrument:note(60) } }) } })
end

if folder == "instrument" then
	return played(preset)
elseif folder == "envelope" then
	return played(daw.instrument({ name = name, envelope = preset }))
elseif folder == "wave" then
	return played(daw.instrument({ name = name, oscillator = daw.osc({ waveforms = { preset } }) }))
elseif folder == "slope" then
	return played(daw.instrument({ name = name, envelope = daw.envelope({ attack_curve = preset }) }))
elseif folder == "temperament" then
	local reference = require("daw.stock")("tuning.equal_a440", "the reference a temperament is checked at").reference
	return daw.scene({ tuning = daw.tuning({ temperament = preset, reference = reference }) })
elseif folder == "tuning" then
	return daw.scene({ tuning = preset })
elseif folder == "scale" then
	return daw.scene({ key = preset:on(60) })
elseif folder == "effect" then
	return daw.scene({ effects = { preset } })
elseif folder == "keyboard" then
	return daw.scene({ input = { daw.input.keyboard({ layout = preset }) } })
elseif folder == "layout" then
	return daw.scene({ input = { daw.input.midi({ layout = preset }) } })
elseif folder == "device" then
	return daw.scene({ input = { daw.input.midi({ device = preset }) } })
end
-- a pattern takes arguments only its scene knows, and a system is checked
-- as it is built, so each is only loaded
return daw.scene({})
