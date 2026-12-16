-- expect: - ErrorKind::Cycle
local loop = {}
loop.self = loop
return synth.scene({ extra = loop })
