-- Reaches for string methods.
return daw.dsp(function()
	local n = ("x"):rep(4)
	return function(x)
		return x + #n
	end
end)
