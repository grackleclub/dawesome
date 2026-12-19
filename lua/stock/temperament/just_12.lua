-- 5-limit just intonation over 12 steps: each interval a small
-- whole-number ratio above the tonic, so chords in its key ring pure.
return daw.temperament({
	ratios = {
		1, -- root
		16 / 15, -- minor second
		9 / 8, -- major second
		6 / 5, -- minor third
		5 / 4, -- major third
		4 / 3, -- perfect fourth
		45 / 32, -- tritone
		3 / 2, -- perfect fifth
		8 / 5, -- minor sixth
		5 / 3, -- major sixth
		9 / 5, -- minor seventh
		15 / 8, -- major seventh
		2, -- octave
	},
})
