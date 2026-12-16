-- expect: 2 ErrorKind::AssigningGlobal { name: "lead" }
lead = synth.instrument({})
return synth.scene({})
