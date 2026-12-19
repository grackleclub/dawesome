-- expect: 3 ErrorKind::NoFile { kind: "instrument", name: "new", have: ["lead", "morph", "sweep"], stock: None }
-- constructors are called directly; the old `.new` entry points are gone
return daw.instrument.new({})
