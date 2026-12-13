-- Runs a module's chunk with its path on `loading`. A constructor the chunk
-- tail-calls, as `return synth.instrument({…})`, loses the chunk's frame,
-- so Rust names it by this path instead.
local loading, chunk, path = ...

local function pop(...)
	loading[#loading] = nil
	return ...
end

return function(...)
	loading[#loading + 1] = path
	return pop(chunk(...))
end
