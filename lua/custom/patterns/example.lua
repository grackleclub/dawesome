-- A pattern of your own: a list of steps, here built for any instrument.
-- A sequence uses it with
--   local riff = synth.custom.patterns.example(lead)
--   synth.sequence({ chain = { riff, riff } })
-- Each step is one grid slot: a note, a chord, synth.rest, or a list of these.
---@param lead synth.Instrument
---@return synth.Step[]
return function(lead)
	return {
		lead:note(60),
		lead:note(63, { duration = 0.5 }), -- steps to sound; may exceed 1
		synth.rest,
		lead:notes({ 67, 70 }), -- a chord
	}
end
