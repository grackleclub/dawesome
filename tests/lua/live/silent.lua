-- Returns nothing on a loud sample.
return daw.dsp(function()
	return function(x)
		if x > 2 then
			return
		end
		return x
	end
end)
