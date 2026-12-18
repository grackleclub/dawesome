-- Runs a module's chunk with its path on `loading`. A constructor the chunk
-- tail-calls, as `return synth.instrument({…})`, loses the chunk's frame,
-- so Rust names it by this path instead.
local loading, chunk, path, requiring, name = ...

local function pop(...)
	loading[#loading] = nil
	requiring[name] = nil
	return ...
end

return function(...)
	loading[#loading + 1] = path
	requiring[name] = true
	return pop(chunk(...))
end
