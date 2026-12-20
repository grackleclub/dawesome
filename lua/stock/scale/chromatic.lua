-- Every tone of the system: degree n is tone n - 1, so a keyboard
-- or sequence using it plays notes exactly as written.

return daw.scale({
	system = daw.system.tone_12,
	tones = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 },
})
