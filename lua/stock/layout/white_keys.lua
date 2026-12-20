-- A MIDI layout: the white keys play the degrees of the input's key, so
-- any scale is under the fingers of C major. C4 plays the tonic, D4 the
-- 2nd, C5 the octave; the black keys play nothing.
--   daw.input.midi({ layout = daw.layout.white_keys, key = daw.scale.dorian:on(daw.note.D4) })

-- the white keys' tones above each C
local white = { 0, 2, 4, 5, 7, 9, 11 }

return {
	name = "white_keys",
	note = 60, -- what C4 plays when the input has no key
	degrees = function()
		local out = {}
		for note = 0, 127 do
			local octave = math.floor(note / 12) - 5 -- octaves above C4
			for i, tone in ipairs(white) do
				if note % 12 == tone then
					out[note] = octave * #white + i
				end
			end
		end
		return out
	end,
}
