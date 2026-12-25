-- Raises on a loud sample.
return daw.dsp(function()
	return function(x)
		if x > 2 then
			error("loud")
		end
		return x
	end
end)
