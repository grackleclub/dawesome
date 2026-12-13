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
		lead:note(64),
		lead:note(65),
		lead:note(67),
		lead:note(64),
		lead:note(60),
		lead:note(62, { duration = 2 }), -- steps to sound; may exceed 1
		synth.rest,
	}
end
