-- instrument/lead.lua is only in the home folder; voice.lua is in both
local lead = require("instrument.lead")
local voice = require("voice")

assert(lead.voice_count == 5, "instrument/lead.lua from the home folder")
assert(voice.from == "song", "the song's own voice.lua comes first")
assert(rawequal(lead, require("instrument.lead")), "run once")

return daw.scene({
	play = { daw.sequence({ steps = { lead:note(60) } }) },
})
