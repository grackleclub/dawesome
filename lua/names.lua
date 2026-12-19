-- What the TUI calls each MIDI note, baked at load: by the scene's key,
-- else by each tone's first spelling. Not part of `daw`.

local key = ...

if key == nil then
	-- chromatic on C names each tone by its first spelling: D♭, not C♯
	local system = require("daw.stock")("system.tone_12", "naming notes in a scene with no key")
	local tones = {}
	for tone = 0, system.tones - 1 do
		tones[#tones + 1] = tone
	end
	key = daw.scale({ system = system, tones = tones }):on(60)
end

local names = {}
for note = 0, 127 do
	local name, octave = key:name(note)
	names[note + 1] = name .. octave
end
return names
