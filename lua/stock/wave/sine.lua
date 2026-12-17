-- A waveform: phase (0 to 1) to amplitude (-1 to 1).
---@type synth.Waveform
return function(phase)
	return math.sin(2 * math.pi * phase)
end
