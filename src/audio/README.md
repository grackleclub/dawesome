# audio

| file | purpose |
| --- | --- |
| [`render.rs`](./render.rs) | `Player`: what the callback runs; never allocates or blocks, and only try_locks for recovery |
| [`device.rs`](./device.rs) | what [`output.audio`](../output/audio.rs) and [`input.audio`](../input/audio.rs) share: opening the device, the counters, formats, and `Error` |
| [`timing.rs`](./timing.rs) | stamps beside live events, paired in the callback into stage timing records for the UI |
| [`watchdog.rs`](./watchdog.rs) | reopens output.audio or input.audio when its callback stops without an error; two failures at a size step both up |
| [`events.rs`](./events.rs) | what `output.audio` and `input.audio` log |
| [`fx`](./fx) | per-sample processors, `core` only |
| [`effect.rs`](./effect.rs) | the chain of effects on the summed output, in scene order: the engine's filters, and `Effect`, a per-sample processor built outside `audio`, such as a Lua one from [`script`](../script); it runs before the clamp, the custom ones share one budget per callback, and one that stops passes its input on, with what it last added faded out |

```mermaid
sequenceDiagram
    box input threads
        participant keyboard as input::keyboard
        participant midi as input::midi
        participant tx as rtrb::Producer
    end
    box audio callback
        participant rx as Feed::Live<br/>rtrb::Consumer
        participant timeline as Feed::Timeline
        participant player as render::Player
        participant fx as fx::Svf
        participant device as device::stream<br/>cpal
    end

    note over tx,rx: one ring per input thread, split by session.rs
    device->>player: fill buffer
    alt live
        keyboard->>tx: Event
        midi->>tx: Event, on its device's own ring
        tx-->>rx: lock-free push
        rx->>player: Event
    else sequenced
        timeline->>player: Event, due on the sample clock
    end
    note over player: voices: phase, wave, envelope
    player->>fx: summed sample
    fx->>device: filtered sample
```

## terms

| term | type | definition |
| ---  | ---  | ---        |
| clip | | recorded audio; a clip loops, whereas a sequence repeats |
| slice | | part of a clip, which can loop as an oscillator waveform or become a cycle of a wavetable |
| loop start | | where a looping clip plays again from |
| loop end | | where a looping clip turns back to its loop start |
| one-shot | | a clip that plays once through, without looping |
| overdub | | recording onto a clip as it loops, layered over what it holds |
| feedback | | a graph connection from a node back to itself |
| clipped | count | samples beyond full scale, each written clamped to it; `Snapshot`, the TUI, and `play`'s stats line |
| stall | count | output.audio's or input.audio's callback went uncalled with no error, so the stream reopened; `Snapshot`, the TUI, and `play`'s stats line |
