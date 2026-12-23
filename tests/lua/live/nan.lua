-- Returns a NaN on a loud sample.
return daw.dsp(function()
	return function(x)
		if x > 2 then
			return 0 / 0
		end
		return x
	end
end)
