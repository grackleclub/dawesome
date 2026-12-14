local function fail()
	error("fails one level up", 2)
end
fail()
return synth.scene({})
