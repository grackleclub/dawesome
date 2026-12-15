-- the default oscillator's wave, which a home folder holds
return function(phase)
	if phase < 0.5 then
		return 1
	end
	return -1
end
