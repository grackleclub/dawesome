# dictionary

## generation

| term | type | definition |
| ---  | ---  | ---        |
| attack | ms | on note start, time to reach peak amplitude |
| decay | ms | after attack: time to reach sustain amplitude |
| sustain | `0.0` - `1.0` | after decay: percentage of max amplitude to sustain |
| release | ms | on note end, time to fall from current level to silence |
| envelope (generator) | `ADSR` | time sections: attack, decay, sustain, release (adds articulation to an oscillator) |
| envelope (follower) | `AR` | attack and release rates, no sections (defines reactivity for a compressor) |
| slope | `lua:func` | points along a sloped curve between two points |
| waveform | `lua:func` | phase (`0.0` to `1.0`) to amplitude (`-1.0` to `1.0`) |
| oscillator | `daw.osc` | an instrument's tone: one waveform is a fixed cycle, and several are cycles blended by position |
| wavetable | `[][]f32` | waveforms baked one cycle each, `wave.table_size` points apiece, and blended by position |
| position | `0.0` - `1.0` | where a wavetable sounds, from its first wave to its last |
| phase | `0.0` - `1.0` | position in oscillation cycle |
| phase increment | `0.0` - `1.0` | phase advanced per frame: frequency / sample rate |
| stride | entries | table entries advanced per frame; double to octave up |
| interpolation |  | blend of the two entries either side of a fractional index |
| seam | `0.0` - `2.0` | step between last and first entry of a cycle; clicks once per cycle |

## signals

| term | type | definition |
| ---  | ---  | ---        |
| sample | `-1.0` - `1.0` | one amplitude value, one channel |
| frame | | one sample per channel; stereo is two |
| sample rate | hz | frames per second, set by the device |
| nyquist | hz | half the sample rate; highest frequency representable |
| aliasing | | harmonics above nyquist folding back as false low frequencies |
| headroom | `0.0` - `1.0` | margin between peak and clipping at 1.0 |
| dc offset | `-1.0` - `1.0` | oscillation mean; rests the speaker cone off-centre |
| decibel | dB | `20 × log10` of an amplitude ratio; +6 dB is about double, -6 dB about half |

## filters

| term | type | definition |
| ---  | ---  | ---        |
| filter | | processor that changes the level of some frequencies more than others |
| cutoff | hz | where a filter acts: the -3 dB point of a lowpass or highpass, the centre of a bandpass, notch, or bell, the midpoint of a shelf |
| resonance | `0.0` - `1.0` | emphasis around the cutoff; 0 is flat, 1 rings hard without self-oscillating |
| damping | `MIN_DAMPING` - `√2` | resonance as the filter computes it (`k`, or 1/Q); lower rings more |
| gain | dB | boost (+) or cut (-) applied by a bell or shelf |
| rolloff | dB/octave | how fast level falls past the cutoff; 12 for the state-variable filter, 6 for a one-pole |
| passband | | frequencies a filter keeps at full level |
| stopband | | frequencies a filter removes |
| lowpass | | keeps frequencies below the cutoff, rolls off above it |
| highpass | | keeps frequencies above the cutoff, rolls off below it |
| bandpass | | keeps a band around the cutoff, rolls off both sides; peaks at 0 dB |
| notch | | removes a narrow band at the cutoff, keeps the rest |
| bell | | boosts or cuts a band around the cutoff by its gain, flat elsewhere; one band of a parametric EQ |
| low shelf | | boosts or cuts everything below the cutoff by its gain, then levels off; a bass knob |
| high shelf | | boosts or cuts everything above the cutoff by its gain, then levels off; a treble knob |
| one-pole | | simplest filter: one value of memory, 6 dB/octave, no resonance; smooths parameters |
| state-variable filter | `svf` | two integrators in a loop, giving lowpass, bandpass, and highpass from shared state; every kind above is a mix of those, and it stays stable when the cutoff moves every sample |
| smoothing | ms | gliding a parameter to a new value rather than jumping to it |
| zipper noise | | audible stepping when a parameter jumps instead of gliding |
| denormal | | float so close to zero that arithmetic on it is very slow; filter state snaps to 0 below `1e-20` |
| impulse response | `[]f32` | a filter's output for one sample of 1.0 followed by silence |
| frequency response | dB per hz | level change at each frequency; the FFT of the impulse response |

## playing

| term | type | definition |
| ---  | ---  | ---        |
| scene | `daw.scene` | what one lua file returns, and its baked result: tempo, the sequences it plays, instruments, timeline, keymap |
| preset | `daw.<folder>.<name>` | reusable file a scene loads by name, from `instrument/`, `wave/`, `envelope/`, etc. |
| session | | one live run of a scene on the output device, from open until drop: device, stream, rings, input |
| `input.*` | | inputs, e.g. `input.keyboard`, `input.midi`, `input.audio` |
| `output.*` | | outputs, e.g. `output.audio` |
| instrument | `daw.instrument` | lua-defined sound: waveform and envelope, baked once |
| temperament | `daw.temperament` | the frequency ratio of each tone, root (`1`) to period (`2` for double/octave) |
| period | ratio | where a temperament's tones repeat; `2` is the octave |
| tuning | `daw.tuning` | a temperament pinned so one reference note sounds at its Hz |
| root | MIDI note | tuning's ratio `1`: the tuning's own, else the tonic of the key each note was played in |
| note | `instrument:note` | one sounding instance of an instrument at a pitch; in a sequence, built by the instrument that plays it |
| chord | `instrument:notes`, `d.chord.V` | notes of one instrument started together; from a key, a numeral's triad |
| step | | one grid slot of a sequence: a note, a chord, `daw.rest`, or a list of these played together |
| pattern | | a list of steps; `chain` plays patterns in order |
| rest | `daw.rest` | a step that starts no note |
| input | `daw.input.*` | input `:connect`ed to instruments |
| device | `daw.input.midi.device` | MIDI hardware device connected to an input, matched by reported name (`device.auto`: every non-passthrough port) |
| channel | `1` - `16` | the MIDI channel an input reads from (omitted: all) |
| layout | `daw.keyboard.*`, `daw.layout.*` | which press plays which degree or note |
| offset | tones | tones between grid rows: 5 for fourths |
| connect | `keys:connect(lead)` | connection through which an audio signal travels |
| voice | | one slot that can sound one note at a time |
| polyphony | count | how many voices exist; 1 is monophonic |
| gate | | held signal; note sounds while high |
| trigger | | instantaneous event; a fixed-length note follows one |
| note stealing | | ending a sounding note to free its slot |
| retrigger | | striking a pitch already sounding |
| all notes off | MIDI CC 123 | every note on an instrument releases, and its release stage plays; one tap of `stop` |
| all sound off | MIDI CC 120 | every note on an instrument stops on the next sample, with no release; a double tap of `stop` |
| double tap | | a second press of a key within `doubletap_threshold` ms of the first |
| autorepeat | | presses the OS sends while a key is held: the first after a delay, then one per interval; without key release reporting, a press within `autorepeat_threshold` ms of the key's last is taken as one |
| buffer | frames | device callback frames `buffer.size` for each output and input; 0: system default |
| deadline | µs | buffer / sample rate; time budget for one callback |
| xrun | | callback missed its deadline; device had no audio |
| load | `0.0` - `inf` | fraction of the deadline used by the worst recent callback |
| tree | | the TUI's drawing of a scene's signal path, left to right in columns `in voice sum mix out`, unlabelled |
| node | | one module of the tree: an input, a voice, the sum, the filter, or the output |
| tap | | a node's copy of its signal for the view to read; `o s g t` are ways of looking at one |
| monitor | `daw.monitor.*` | a view of a tap: gain, oscilloscope, spectrograph, tuner, toggled by `g` `o` `s` `t` and listed by value in `tui.monitor.show` and a scene's `show`; in a tree node, the gain a bar down its left and the rest stacked beside it, each named over its graph; each in its own box while its node is maximized (`m`) |
| mode | `INSTRUMENT` `NAVIGATE` | what the computer keyboard does in the TUI: play the focused voice, or move focus and toggle monitors |
| alert | | a warning or error that correlates with bad sound, marked `alert = true`; it flashes in the footer, which lies along the lowest pane's bottom border |
| diagnostics | `d` | the errors and warnings a scene's load reports, as `dawesome check` prints them; and the TUI pane that shows them in its log with latency and meters, which `d` shows or hides (`tui.diagnostics.visible` at start) |

## theory

| term | type | definition |
| ---  | ---  | ---        |
| system | `daw.system` | musical context: tuning, temperament, spelling, and naming |
| tone | integer | a system's smallest step: one semitone in 12-tone |
| period | tones | a system's repetition interval (octave, tritave, etc.) |
| scale | `daw.scale` | tones above a root; a set or subset of system's tones |
| mode | `scale:mode(n)` | a scale, shifted (dorian is ionian from 2nd mode) |
| key | `daw.key` | a scale on a tonic note: `daw.scale.dorian:on(daw.note.D4)` |
| tonic | note | degree 1 of a key, the root note of a scale |
| degree | `1` - | a note's place in a key's scale, from the tonic as 1 |
| numeral | `V`, `ii` | a chord on a key's degree: upper case major, lower minor |
| bound | `d.chord.V` | a chord taken from a key; plays the same in any sequence |
| unbound | `daw.chord.V`, `daw.degree(3)` | a chord with no key yet; plays in its sequence's key, else the key of the sequence whose chain holds it, else the scene's |
| inversion | `V:over(3)` | a chord with another of its tones in the bass |
| slash chord | `iv:over(d:degree(5))` | a chord over a bass note that may be no tone of it |
| transposition | tones | how far an instrument sounds from what is written: `clarinet:transpose(-2)` |
| spelling | `"♯4"` | a degree as named by chart or Nashville Number convention |
| alphabet rule | | all scales contain each letter exactly once |
| accidental | `♯` `♭` `𝄪` `𝄫` | adjustment up or down a tone or two, helps preserve alphabet rule |
