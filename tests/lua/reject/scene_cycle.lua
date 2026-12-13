-- expect: extra.self contains itself; a scene cannot hold a cycle
-- expect-variant: ErrorKind::Cycle
local loop = {}
loop.self = loop
return synth.scene({ extra = loop })
