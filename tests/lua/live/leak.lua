-- Builds a table on a loud sample.
return daw.dsp(function()
	return function(x)
		if x > 2 then
			local t = { x }
			return t[1]
		end
		return x
	end
end)
