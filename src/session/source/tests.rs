use super::*;
use crate::audio::tee;

fn stereo(frames: &[(f32, f32)]) -> Stream {
    let (mut tx, tee) = tee(8, 2);
    for &(left, right) in frames {
        tx.push(left).unwrap();
        tx.push(right).unwrap();
    }
    Stream::new("output.audio", 48_000.0, tee)
}

fn read(sources: &mut Sources) -> Vec<f32> {
    sources.keep(8);
    sources.read();
    sources.recent().to_vec()
}

const MIX: Selection = Selection {
    stream: 0,
    pick: Pick::Mix,
};

#[test]
fn a_channel_reads_only_its_samples() {
    let selection = Selection {
        stream: 0,
        pick: Pick::Channel(1),
    };
    let mut sources = Sources::new(vec![stereo(&[(1.0, -1.0), (0.5, 0.25)])], selection);
    assert_eq!(read(&mut sources), [-1.0, 0.25]);
}

#[test]
fn the_mix_is_the_mean_of_every_channel() {
    let mut sources = Sources::new(vec![stereo(&[(1.0, 1.0), (1.0, 0.0)])], MIX);
    assert_eq!(read(&mut sources), [1.0, 0.5]);
}

#[test]
fn every_stream_is_drained_and_only_the_selected_one_read() {
    let mut sources = Sources::new(
        vec![stereo(&[(1.0, 1.0)]), stereo(&[(0.5, 0.5), (0.5, 0.5)])],
        Selection {
            stream: 1,
            pick: Pick::Mix,
        },
    );
    assert_eq!(read(&mut sources), [0.5, 0.5]);
    assert!(sources
        .streams
        .iter()
        .all(|s| s.tee.as_ref().unwrap().samples.slots() == 0));
}

#[test]
fn next_walks_each_streams_mix_then_channels_and_wraps() {
    let channels = [2, 1];
    let mut at = MIX;
    let mut seen = Vec::new();
    for _ in 0..5 {
        at = at.next(&channels);
        seen.push(at);
    }
    let pick = |stream, pick| Selection { stream, pick };
    assert_eq!(
        seen,
        [
            pick(0, Pick::Channel(0)),
            pick(0, Pick::Channel(1)),
            pick(1, Pick::Mix),
            pick(0, Pick::Mix),
            pick(0, Pick::Channel(0)),
        ]
    );
}

#[test]
fn a_selection_naming_no_stream_is_ignored() {
    let mut sources = Sources::new(vec![stereo(&[])], MIX);
    sources.select(Selection {
        stream: 3,
        pick: Pick::Mix,
    });
    assert_eq!(sources.selection, MIX);
}

#[test]
fn the_name_says_the_stream_and_the_pick() {
    let mut sources = Sources::new(vec![stereo(&[])], MIX);
    assert_eq!(sources.to_string(), "output.audio mix");
    sources.select(MIX.next(&[2]));
    assert_eq!(sources.to_string(), "output.audio ch 1");
}

#[test]
fn recent_keeps_the_newest_samples() {
    let frames = [(1.0, 1.0), (0.5, 0.5), (0.0, 0.0)];
    let mut sources = Sources::new(vec![stereo(&frames)], MIX);
    sources.keep(2);
    sources.read();
    assert_eq!(sources.recent(), [0.5, 0.0]);
}

#[test]
fn a_new_selection_forgets_the_old_samples() {
    let mut sources = Sources::new(vec![stereo(&[(1.0, 1.0)])], MIX);
    sources.keep(4);
    sources.read();
    sources.select(MIX.next(&[2]));
    assert!(sources.recent().is_empty());
}

#[test]
fn a_missing_stream_reads_nothing_and_says_so() {
    let input = Selection {
        stream: 1,
        pick: Pick::Mix,
    };
    let streams = vec![
        stereo(&[(1.0, 1.0)]),
        Stream::missing("input.audio", 48_000.0),
    ];
    let mut sources = Sources::new(streams, input);
    assert!(read(&mut sources).is_empty());
    assert_eq!(sources.to_string(), "input.audio (none)");
    assert!(sources.is_open("output.audio"));
    assert!(!sources.is_open("input.audio"));
}

#[test]
fn next_passes_over_a_missing_stream_at_its_mix() {
    let channels = [1, 0];
    let input = MIX.next(&channels);
    assert_eq!(
        input,
        Selection {
            stream: 1,
            pick: Pick::Mix
        }
    );
    assert_eq!(input.next(&channels), MIX);
}

#[test]
fn every_stream_keeps_its_own_window() {
    let (mut a_tx, a) = tee(8, 1);
    let (mut b_tx, b) = tee(8, 2);
    let mut sources = Sources::new(
        vec![
            Stream::new("morph", 48_000.0, a),
            Stream::new("output.audio", 48_000.0, b),
        ],
        Selection {
            stream: 1,
            pick: Pick::Channel(0),
        },
    );
    sources.keep(4);
    for s in [0.1, 0.2] {
        a_tx.push(s).unwrap();
    }
    for s in [0.4, 0.0] {
        b_tx.push(s).unwrap();
    }
    sources.read();
    assert_eq!(sources.window(0), [0.1, 0.2]);
    assert_eq!(sources.window(1), [0.2]);
    assert_eq!(sources.recent(), [0.4]);
    assert_eq!(sources.len(), 2);
    assert_eq!(sources.name(0), "morph");
    assert_eq!(sources.rate(1), 48_000.0);
}

#[test]
fn a_missing_stream_has_an_empty_window() {
    let mut sources = Sources::new(
        vec![Stream::missing("input.audio", 48_000.0)],
        Selection {
            stream: 0,
            pick: Pick::Mix,
        },
    );
    sources.keep(4);
    sources.read();
    assert!(sources.window(0).is_empty());
}
