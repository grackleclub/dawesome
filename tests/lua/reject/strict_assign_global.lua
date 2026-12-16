-- expect: 2 ErrorKind::Runtime { message: "assigning global 'lead'; declare it with `local lead`", traceback: [] }
lead = synth.instrument({})
return synth.scene({})
