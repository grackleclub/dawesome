# devices

MIDI devices. A scene with MIDI input adds `devices/<slug>.lua` for each connected MIDI device without one, and never touches an existing file. `Arturia KeyStep 32` is `synth.device["arturia-keystep-32"]`.

```lua
local keystep = synth.input.midi({ device = synth.device["arturia-keystep-32"] })
keystep:connect(synth.instrument.lead)
```

With no MIDI system, nothing is added.
