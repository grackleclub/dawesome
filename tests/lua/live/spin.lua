-- Never returns from its first sample.
return daw.dsp(function()
	return function(x)
		if x > 2 then
			while true do
			end
		end
		return x
	end
end)
