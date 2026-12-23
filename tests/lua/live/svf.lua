-- The engine's state-variable lowpass, src/audio/fx/svf.rs, at a fixed
-- cutoff.
return daw.dsp(function(rate, p)
	local g = math.tan(math.pi * p.cutoff / rate)
	local k = p.damping
	local a1 = 1 / (1 + g * (g + k))
	local a2 = g * a1
	local a3 = g * a2
	local ic1, ic2 = 0, 0

	return function(x)
		local v3 = x - ic2
		local v1 = a1 * ic1 + a2 * v3
		local v2 = ic2 + a2 * ic1 + a3 * v3
		ic1 = 2 * v1 - ic1
		ic2 = 2 * v2 - ic2
		return v2
	end
end, { cutoff = 1000, damping = 1.4142135 })
