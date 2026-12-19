-- A waveform: phase (0 to 1) to amplitude (-1 to 1).
---@type daw.Waveform
return function(phase)
	if phase < 0.5 then
		return 1
	end
	return -1
end
