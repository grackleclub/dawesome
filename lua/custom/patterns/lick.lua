-- You know the one. A finishing cliché.
-- A sequence plays it with
--   local lick = synth.custom.patterns.lick(lead)
--   synth.sequence({ division = 4, chain = { lick } })
-- Each step is one grid slot: a note, a chord, synth.rest, or a list of these.
---@param lead synth.Instrument
---@return synth.Step[]
return function(lead)
	return {
		lead:note(60, { duration = 0.1 }),
		lead:note(62, { duration = 0.2 }),
		lead:note(63),
		lead:note(65),
		lead:note(62, { duration = 0.9 }),
		synth.rest,
		lead:note(58),
		lead:note(60, { duration = 1.0 }),
	}
end
