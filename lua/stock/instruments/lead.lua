-- An instrument. A scene plays it with
--   local lead = require("instruments.lead")
--   return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })
-- Copy this file to start another; its file name is its name.

return synth.instrument({
	oscillator = synth.osc({ waveforms = { require("waves.sine") } }), -- waves/ has more
	envelope = synth.envelope({
		attack = 5, -- ms
		release = 200, -- ms
		-- decay = 100, -- ms
		-- sustain = 0.7, -- 0 to 1
		-- attack_curve = synth.slope.exponential(2),
	}),
	-- voice_count = 4, -- notes at once; 1 is mono
	-- name = "lead", -- shown in reports; the file name is shown otherwise
})
