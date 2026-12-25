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

fn read(sources: &mut Sources, stream: usize) -> Vec<f32> {
    sources.keep(8);
    sources.read();
    sources.window(stream).to_vec()
}

#[test]
fn the_mix_is_the_mean_of_every_channel() {
    let mut sources = Sources::new(vec![stereo(&[(1.0, 1.0), (1.0, 0.0)])]);
    assert_eq!(read(&mut sources, 0), [1.0, 0.5]);
}

#[test]
fn every_stream_is_drained() {
    let mut sources = Sources::new(vec![
        stereo(&[(1.0, 1.0)]),
        stereo(&[(0.5, 0.5), (0.5, 0.5)]),
    ]);
    assert_eq!(read(&mut sources, 1), [0.5, 0.5]);
    assert!(sources
        .streams
        .iter()
        .all(|s| s.tee.as_ref().unwrap().samples.slots() == 0));
}

#[test]
fn a_window_keeps_the_newest_samples() {
    let frames = [(1.0, 1.0), (0.5, 0.5), (0.0, 0.0)];
    let mut sources = Sources::new(vec![stereo(&frames)]);
    sources.keep(2);
    sources.read();
    assert_eq!(sources.window(0), [0.5, 0.0]);
}

#[test]
fn a_missing_stream_reads_nothing_and_says_so() {
    let streams = vec![
        stereo(&[(1.0, 1.0)]),
        Stream::missing("input.audio", 48_000.0),
    ];
    let mut sources = Sources::new(streams);
    assert!(read(&mut sources, 1).is_empty());
    assert_eq!(sources.rate_of("input.audio"), Some(48_000.0));
    assert_eq!(sources.rate_of("midi"), None);
}

#[test]
fn every_stream_keeps_its_own_window() {
    let (mut a_tx, a) = tee(8, 1);
    let (mut b_tx, b) = tee(8, 2);
    let mut sources = Sources::new(vec![
        Stream::new("morph", 48_000.0, a),
        Stream::new("output.audio", 48_000.0, b),
    ]);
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
    assert_eq!(sources.len(), 2);
    assert_eq!(sources.name(0), "morph");
    assert_eq!(sources.rate(1), 48_000.0);
}
