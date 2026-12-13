-- instruments/lead.lua is only in the custom folder; voice.lua is in both
local lead = synth.custom.instruments.lead
local voice = require("voice")

assert(lead.voice_count == 5, "instruments/lead.lua from the custom folder")
assert(voice.from == "song", "the song's own voice.lua comes first")
assert(rawequal(lead, synth.custom.instruments.lead), "run once")

return synth.scene({
	play = { synth.sequence({ steps = { lead:note(60) } }) },
})
