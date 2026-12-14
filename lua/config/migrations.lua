-- Changes to config.lua options, under the release that made them, oldest
-- first. Loading a file applies every release after its `version`, in
-- order, and so does rebuilding it (`synth config`); a file with no
-- version gets them all.
-- A change is one of:
--   { move = "old.path", to = "new.path" }: the value moves unchanged
--   { rename = "path", from = old, to = new }: one value of an option renamed
--   { remove = "path" }: the option is gone, and so is its value
return {
	{
		"0.21.0",
		{
			{ rename = "tui.source.stream", from = "output", to = synth.output.audio },
			{ rename = "tui.source.stream", from = "capture", to = synth.input.audio },
		},
	},
	{
		"0.27.0",
		{
			{ move = "log.trim_size_kb", to = "log.size" },
		},
	},
	{
		"0.30.0",
		{
			{ remove = "tui.log.show" },
			{ remove = "tui.log.fade" },
		},
	},
}
