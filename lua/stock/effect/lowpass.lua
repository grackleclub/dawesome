-- An effect. A scene uses it with
--   return daw.scene({ effects = { daw.effect.lowpass } })

return daw.filter.lowpass({
	cutoff = 1200, -- Hz
	resonance = 0.3, -- 0 to 1
})

-- other filters take the same shape:
--   daw.filter.highpass({ cutoff = 200 })
--   daw.filter.bell({ cutoff = 800, gain = 6 }) -- dB
--   daw.filter.low_shelf({ cutoff = 150, gain = -3 })
