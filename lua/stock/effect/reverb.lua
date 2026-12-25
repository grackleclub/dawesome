-- An effect in Lua, called once per sample on the audio thread: see
-- `daw.dsp`. A scene uses it with
--   return daw.scene({ effects = { daw.effect.reverb } })
-- Copy this file to start another; its file name is its name.
--
-- Costs far more than a filter in Rust: about as much as 60 voices.
--
-- Eight damped feedback combs side by side, then four allpasses in a row.
-- Lengths are in samples at 44.1 kHz.
return daw.dsp(function(rate, p)
	local function line(n)
		local t = {}
		for i = 1, n do
			t[i] = 0
		end
		return t
	end

	local scale = rate / 44100
	local combs, passes = {}, {}
	for i, n in ipairs({ 1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617 }) do
		n = math.floor(n * scale)
		combs[i] = { line = line(n), len = n, at = 1, low = 0 }
	end
	for i, n in ipairs({ 556, 441, 341, 225 }) do
		n = math.floor(n * scale)
		passes[i] = { line = line(n), len = n, at = 1 }
	end
	local feedback, damp, wet = p.feedback, p.damp, p.wet

	return function(x)
		local input, out = x * 0.015, 0
		for i = 1, 8 do
			local c = combs[i]
			local at = c.at
			local y = c.line[at]
			local low = y * (1 - damp) + c.low * damp
			c.low = low
			c.line[at] = input + low * feedback
			c.at = at % c.len + 1
			out = out + y
		end
		for i = 1, 4 do
			local a = passes[i]
			local at = a.at
			local held = a.line[at]
			a.line[at] = out + held * 0.5
			a.at = at % a.len + 1
			out = held - out
		end
		return x * (1 - wet) + out * wet
	end
end, { feedback = 0.84, damp = 0.2, wet = 0.3 })
