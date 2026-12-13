-- The lick: D E F G E C D in eighth notes, ending on a long D, for any
-- instrument. A sequence plays it with
--   local lick = synth.custom.patterns.lick(lead)
--   synth.sequence({ division = 2, chain = { lick, lick } }) -- 2 steps per beat
-- Each step is one grid slot: a note, a chord, synth.rest, or a list of these.
---@param lead synth.Instrument
---@return synth.Step[]
return function(lead)
	return {
		lead:note(62),
		lead:note(64, { duration = 0.5 }), -- steps to sound; may exceed 1
		lead:note(65),
		lead:note(67, { velocity = 112 }), -- 1 to 127
		lead:note(64, { duration = 2 }),
		synth.rest,
		lead:note(60),
		lead:notes({ 50, 62 }, { duration = 2 }), -- a chord: D in octaves
	}
end
