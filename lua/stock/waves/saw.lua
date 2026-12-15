-- A waveform: phase (0 to 1) to amplitude (-1 to 1).
-- rises from 0, so the jump falls mid-cycle and the wrap is smooth
---@type synth.Waveform
return function(phase)
	if phase < 0.5 then
		return 2 * phase
	end
	return 2 * phase - 2
end
