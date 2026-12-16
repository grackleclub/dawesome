-- expect: 3 ErrorKind::NoFile { kind: "instrument", name: "new", folder: "instruments", have: ["lead", "morph", "sweep"], stock: None }
-- constructors are called directly; the old `.new` entry points are gone
return synth.instrument.new({})
