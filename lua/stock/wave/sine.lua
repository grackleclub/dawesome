-- A waveform: phase (0 to 1) to amplitude (-1 to 1).
---@type daw.Waveform
return function(phase)
	return math.sin(2 * math.pi * phase)
end
