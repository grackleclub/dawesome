-- expect: :3: no instrument 'new' in instruments/; have lead, morph, sweep
-- constructors are called directly; the old `.new` entry points are gone
return synth.instrument.new({})
