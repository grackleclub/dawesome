-- Every settings.lua option, in the order `dawesome edit settings` writes them.
-- A setting is { key, default, type, comment }; a table of settings is
-- { key, { ...settings }, comment = ... }, whose LuaLS class is named for
-- its path: `tui.source` is daw.ConfigTuiSource.
local palette = daw.theme.default

return {
	{ "version", "0.42.1", "string", "the release that last changed this file" },
	{
		"buffer",
		{
			{ "size", 0, "integer", "frames per callback, for output and input (0: system default)" },
			{ "fixed", false, "boolean", "true: never change size, even when failing; false: auto size-up" },
			{ "max", 1024, "integer", "frames, the largest size fallback may step to" },
			{
				"fallback_factor",
				2,
				"integer",
				"after two failures at n frames, try n * fallback_factor",
			},
			{
				"mute_fade",
				5,
				"number",
				"ms a voice or the output takes to fade out on mute and back in on unmute, 0.1 to 100",
			},
		},
		comment = "the audio callback: its size, and the mute fade",
	},
	{
		"editor",
		"",
		"string",
		'editor after VISUAL and EDITOR ("": code --wait in VS Code, notepad on Windows, else vi)',
	},
	{
		"index_poll",
		1000,
		"number",
		"ms between looks for added, renamed, or deleted files in DAWESOME_HOME while edit or tui runs",
	},
	{
		"input",
		{
			{
				"queue",
				256,
				"integer",
				"events each input's ring holds for the audio thread: the keyboard's, and one per MIDI port",
			},
			{
				"keyboard",
				{
					{ "velocity_default", 127, "integer", "1 to 127, for every note; a key has no depth to time" },
					{ "gate_default", 200, "number", "ms; note length when the terminal cannot report key release" },
					{
						"autorepeat_threshold_default",
						60,
						"number",
						"ms; without key release, a press this soon after the key's last is OS autorepeat (0: off)",
					},
					{
						"doubletap_threshold_default",
						400,
						"number",
						"ms; a second press this soon is a double tap, 0 to 1000 (0: off)",
					},
					{ "octave_default", -1, "integer", "the octave shift to start at; 0 plays the layout as written" },
					{ "octave_low_default", 2, "integer", "octaves octave_down may move from the start" },
					{ "octave_high_default", 3, "integer", "octaves octave_up may move from the start" },
				},
			},
			{
				"audio",
				{
					{
						"channel",
						0,
						"integer",
						"which device input channel the input.audio meter shows (1-indexed, 0: loudest)",
					},
				},
				comment = "hardware device input",
			},
		},
		comment = "inputs",
	},
	{
		"watchdog",
		{
			{ "threshold_ms", 200, "number", "silence in ms that counts as a stall" },
			{ "threshold_buffers", 8, "integer", "the same counted in buffers" },
			{
				"strict",
				false,
				"boolean",
				"true: a stall at the lesser of the two; false: at the greater",
			},
			{ "retry_ms", 500, "number", "ms between reopen attempts" },
		},
		comment = "reopens a stream whose callback stops without an error",
	},
	{
		"tui",
		{
			{ "poll", 16, "number", "ms between redraws and key reads" },
			{ "meter_hold", 560, "number", "ms a peak holds before it falls" },
			{ "meter_fall", 280, "number", "ms to fall across the whole meter" },
			{ "meter_floor", -60, "number", "dB, the quietest level the meter shows" },
			{
				"meter_latency",
				{
					{ "window", 5000, "number", "ms of readings each row keeps" },
					{
						"records",
						1024,
						"integer",
						"timing records queued for the view, allocated once at start",
					},
					{ "floor", 0.01, "number", "ms, left end of the scale" },
					{ "ceil", 100, "number", "ms, right end of the scale" },
					{
						"input",
						{
							{ "warn", 1, "number", "where a reading turns yellow" },
							{ "danger", 5, "number", "where it turns red" },
						},
						comment = "ms, key read until pushed",
					},
					{
						"midi",
						{
							{ "warn", 1, "number", "where a reading turns yellow" },
							{ "danger", 5, "number", "where it turns red" },
						},
						comment = "ms, MIDI message arrived until pushed",
					},
					{
						"render",
						{
							{ "warn", 5, "number", "where a reading turns yellow" },
							{ "danger", 10, "number", "where it turns red" },
						},
						comment = "ms, pushed until the callback applied it",
					},
					{
						"output",
						{
							{ "warn", 10, "number", "where a reading turns yellow" },
							{ "danger", 20, "number", "where it turns red" },
						},
						comment = "ms, the driver's playback - callback",
					},
					{
						"total",
						{
							{ "warn", 10, "number", "where a reading turns yellow" },
							{ "danger", 20, "number", "where it turns red" },
						},
						comment = "ms, input or midi + render + output per note",
					},
				},
			},
			{
				"meter_fps",
				{
					{ "warn", 30, "number", "where a reading turns yellow" },
					{ "danger", 24, "number", "where it turns red" },
				},
				comment = "frames per second; the view warns below these",
			},
			{
				"faults",
				64,
				"integer",
				"faults each thread queues for the view, allocated once at start",
			},
			{
				"source",
				{
					{ "tee", 100, "number", "ms of each stream its tee holds for the view to drain" },
				},
			},
			{
				"scope",
				{
					{ "history", 250, "number", "ms of the source kept to find a trigger in" },
					{ "cycles", 2, "number", "cycles of the sounding pitch the window spans" },
				},
			},
			{
				"spectrum",
				{
					{
						"size",
						4096,
						"integer",
						"samples per transform, a power of two: finer bins, slower to follow",
					},
					{ "floor", -60, "number", "dB, the quietest level the spectrum shows" },
					{ "height", 50, "number", "percent of a zoomed node the spectrum takes" },
				},
			},
			{
				"keyboard",
				{
					{ "notes", 4, "integer", "held notes the keyboard's box lists, at most 16" },
				},
			},
			{
				"log",
				{
					{ "rows", 4, "integer", "events the log pane shows at once" },
					{ "queue", 256, "integer", "events queued for the view, allocated once at start" },
					{ "history", 1000, "integer", "events the log pane keeps to scroll back through" },
					{
						"color",
						{
							{
								"error",
								palette.error,
								"string|integer|table",
								"an error, and its count in the footer",
							},
							{
								"warn",
								palette.warn,
								"string|integer|table",
								"a warning, its count, and events lost",
							},
							{ "info", palette.accent, "string|integer|table", "an info event" },
							{ "debug", palette.primary, "string|integer|table", "a debug event" },
							{ "trace", "magenta", "string|integer|table", "a trace event" },
							{
								"inactive",
								palette.neutral_dark,
								"string|integer|table",
								"a row's time and keys",
							},
						},
					},
				},
				comment = "the debug pane's log: dawesome's events and the scene's diagnostics",
			},
			{
				"monitor",
				{
					{
						"tuner_interval",
						0,
						"number",
						"least ms between a tuner's pitch detections; 0 detects every refresh; 0 to 2000",
					},
					{
						"tuner_low",
						25,
						"number",
						"Hz, the lowest pitch a tuner detects; 10 to 5000, below tuner_high; a period past 4096 samples reads nothing",
					},
					{ "tuner_high", 2000, "number", "Hz, the highest pitch a tuner detects; 10 to 5000" },
					{
						"show",
						{
							{
								"voice",
								{
									daw.monitor.gain,
									daw.monitor.oscilloscope,
									daw.monitor.spectrograph,
									daw.monitor.tuner,
								},
								"daw.Monitor[]",
								"monitors each instrument shows at start, unless its scene's show names it",
							},
							{
								"through",
								{
									daw.monitor.gain,
									daw.monitor.oscilloscope,
									daw.monitor.spectrograph,
									daw.monitor.tuner,
								},
								"daw.Monitor[]",
								"monitors the input heard through the mix shows at start",
							},
							{
								"out",
								{
									daw.monitor.gain,
									daw.monitor.oscilloscope,
									daw.monitor.spectrograph,
									daw.monitor.tuner,
								},
								"daw.Monitor[]",
								"monitors the output shows at start",
							},
						},
					},
					{
						"gain",
						{
							{
								"color",
								{
									{ "active", palette.accent, "string|integer|table", "the bar" },
									{
										"warn",
										palette.warn,
										"string|integer|table",
										"the bar near clipping",
									},
									{
										"clip",
										palette.error,
										"string|integer|table",
										"the bar, clipped, and the clip history",
									},
									{
										"muted",
										palette.warn,
										"string|integer|table",
										"the bar of a muted node",
									},
									{
										"floor",
										palette.primary,
										"string|integer|table",
										"the mark of a live tap below the meter floor",
									},
								},
							},
						},
					},
					{
						"scope",
						{
							{
								"color",
								{
									{ "active", palette.accent, "string|integer|table", "the trace" },
									{
										"muted",
										palette.warn,
										"string|integer|table",
										"the trace of a muted node",
									},
									{
										"grid",
										palette.neutral_dark,
										"string|integer|table",
										"the zero line",
									},
								},
							},
						},
					},
					{
						"spectrum",
						{
							{
								"color",
								{
									{ "active", palette.accent, "string|integer|table", "the bars" },
									{
										"muted",
										palette.neutral_light,
										"string|integer|table",
										"the bars of a muted node",
									},
								},
							},
						},
					},
				},
			},
			{
				"footer",
				{
					{ "fade", 4000, "number", "ms a warning or error stays in the footer" },
					{ "flash", 600, "number", "ms an alert flashes before it settles" },
					{ "blink", 150, "number", "ms an alert stays reversed, then plain, while it flashes" },
				},
			},
			{
				"diagnostics",
				{ { "visible", false, "boolean", "whether the diagnostics pane shows at start" } },
			},
			{ "unmute_auto", false, "boolean", "entering INSTRUMENT on a muted voice unmutes it" },
			{ "unmute_warn", true, "boolean", "warn when entering INSTRUMENT on a muted voice" },
			{
				"mode",
				{
					{
						"color",
						{
							{
								"navigate",
								palette.primary,
								"string|integer|table",
								"NAVIGATE: the footer's mode tab and the focused node; the scene title and menu in every mode",
							},
							{
								"instrument",
								palette.accent,
								"string|integer|table",
								"INSTRUMENT: the footer's mode tab and the focused node",
							},
						},
					},
				},
			},
			{
				"shortcut",
				{
					{
						"color",
						palette.primary,
						"string|integer|table",
						"a shortcut key where it shows, in NAVIGATE",
					},
				},
			},
			{
				"graph",
				{
					{
						"color",
						{
							{
								"inactive",
								palette.neutral_dark,
								"string|integer|table",
								"a node with no tap; a row number in INSTRUMENT",
							},
						},
					},
				},
			},
			{
				"meter",
				{
					{
						"color",
						{
							{
								"ok",
								palette.accent,
								"string|integer|table",
								"fps, latency, or a level in health",
							},
							{ "warn", palette.warn, "string|integer|table", "past its warn" },
							{ "danger", palette.error, "string|integer|table", "past its danger" },
							{
								"inactive",
								palette.neutral_dark,
								"string|integer|table",
								"a meter's empty track and dim labels",
							},
							{
								"max",
								palette.neutral_light,
								"string|integer|table",
								"a latency bar's max mark",
							},
						},
					},
				},
			},
			{
				"color",
				{
					{
						"background",
						palette.surface.primary,
						"string|integer|table",
						"the whole frame's fill; unset, as the default theme leaves it, keeps the terminal's",
						source = "palette.surface.primary",
					},
				},
			},
			{
				"popup",
				{
					{
						"color",
						{
							{
								"border",
								palette.warn,
								"string|integer|table",
								"help and the quit prompt's frame",
							},
							{ "background", palette.surface.secondary, "string|integer|table", "their fill" },
							{ "key", palette.primary, "string|integer|table", "every key name in them" },
							{
								"text",
								palette.text,
								"string|integer|table",
								"what the keys do, headings, and the words",
							},
							{ "shadow", "black", "string|integer|table", "their shadow" },
							{
								"under",
								palette.neutral_dark,
								"string|integer|table",
								"what they cover, dimmed",
							},
						},
					},
				},
			},
		},
	},
	{
		"log",
		{
			{
				"level",
				daw.log.level.debug,
				"daw.log.level.debug|daw.log.level.info|daw.log.level.warn|daw.log.level.error",
				"the least severe event log.jsonl records; RUST_LOG and --log-level override it",
			},
			{ "age", 24, "integer", "hours of rotated log kept" },
			{ "size", 1024, "integer", "KiB of log kept; log.jsonl rotates once it alone reaches this" },
			{
				"strict",
				false,
				"boolean",
				"true: prune past either age or size (embedded); false: only past both (desktop)",
			},
		},
	},
	{ "scene", { { "bpm_default", 120, "number", "beats per minute" } } },
	{
		"instrument",
		{
			{ "voice_count_default", 32, "integer", "notes it can sound at once; 1 is mono" },
			{
				"count_warn",
				1024,
				"integer",
				"warn when a scene builds more instruments than this (e.g. built inside a loop)",
			},
			{ "steal_glide", 5, "number", "ms a stolen voice takes to ease to the new note's velocity, 1 to 50" },
		},
	},
	{
		"note",
		{
			{ "duration_default", 0.5, "number", "steps to sound; may exceed 1" },
			{ "velocity_default", 127, "integer", "1 to 127" },
		},
	},
	{
		"sequence",
		{
			{ "division_default", 1, "number", "steps per beat; 4 = sixteenths" },
			{ "loop_default", 1, "integer", "times to play the chain" },
		},
	},
	{ "lfo", { { "rate_default", 1, "number", "Hz" } } },
	{
		"osc",
		{ { "position_mod", { { "depth_default", 0.25, "number", "0 to 1, either side of position" } } } },
	},
	{
		"filter",
		{
			{ "resonance_default", 0, "number", "0 (flat) to 1 (rings hard); not on shelves" },
			{ "gain_default", 0, "number", "dB; only on bell and shelves" },
			{ "cutoff_glide", 5, "number", "ms the cutoff takes to glide to a new value, 1 to 100" },
		},
	},
	{
		"wave",
		{
			{ "table_size", 2048, "integer", "points per waveform cycle, 256 to 8192" },
		},
	},
	{
		"slope",
		{
			{ "points", 1024, "integer", "points per envelope curve and osc slope, 16 to 8192" },
		},
	},
}
