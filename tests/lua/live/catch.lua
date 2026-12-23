-- Reaches for what could catch the budget's error.
return daw.dsp(function()
	local guard = pcall
	return function(x)
		guard(function() end)
		return x
	end
end)
