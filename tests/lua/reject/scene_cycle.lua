-- expect: - ErrorKind::Cycle
local loop = {}
loop.self = loop
return daw.scene({ extra = loop })
