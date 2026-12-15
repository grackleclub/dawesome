-- A waveform: phase (0 to 1) to amplitude (-1 to 1).
-- 0 at phase 0
---@type synth.Waveform
return function(phase)
	if phase < 0.25 then
		return 4 * phase
	elseif phase < 0.75 then
		return 2 - 4 * phase
	end
	return 4 * phase - 4
end
