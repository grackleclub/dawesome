-- Changes to config.lua options, under the release that made them, oldest
-- first. Rebuilding a file (`synth config`) applies every release after
-- the file's `version`, in order; a file with no version gets them all.
-- A change is one of:
--   { move = "old.path", to = "new.path" }: the value moves unchanged
--   { rename = "path", from = old, to = new }: one value of an option renamed
return {
	{
		"0.21.0",
		{
			{ rename = "tui.source.stream", from = "output", to = "output.audio" },
		},
	},
}
