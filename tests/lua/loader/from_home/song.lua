-- instruments/lead.lua is only in the home folder; voice.lua is in both
local lead = require("instruments.lead")
local voice = require("voice")

assert(lead.voice_count == 5, "instruments/lead.lua from the home folder")
assert(voice.from == "song", "the song's own voice.lua comes first")
assert(rawequal(lead, require("instruments.lead")), "run once")

return synth.scene({
	play = { synth.sequence({ steps = { lead:note(60) } }) },
})
