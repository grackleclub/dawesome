-- What the TUI calls each MIDI note, baked at load: by the scene's key,
-- else by each tone's first spelling. Not part of `daw`.

local key = ...

if key == nil then
	-- chromatic on C names each tone by its first spelling: D♭, not C♯
	key = require("daw.stock")("scale.chromatic", "naming notes in a scene with no key"):on(60)
end

local names = {}
for note = 0, 127 do
	local name, octave = key:name(note)
	names[note + 1] = name .. octave
end
return names
