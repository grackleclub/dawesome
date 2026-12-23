-- Ionian, the major scale: the do re mi of most Western music.
-- Tones count up from the root, in tones of the system (one tone is one semitone in 12-tone).
return daw.scale({
	system = daw.system.tone_12,
	tones = { 0, 2, 4, 5, 7, 9, 11 },
	nickname = "major", -- shown in views; never looked up
})
