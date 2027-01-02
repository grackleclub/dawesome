use super::*;
use std::time::Duration;

fn at(base: Instant, ms: u64, fault: Fault) -> Stamped {
    Stamped {
        at: base + Duration::from_millis(ms),
        fault,
    }
}

// the later ring is drained first, so only the stamps can put the
// underrun last
#[test]
fn drain_orders_every_ring_by_time() {
    let base = Instant::now();
    let mut faults = Faults::new(4);
    let mut audio = faults.ring();
    let mut input = faults.ring();
    let underrun = Fault::OutputAudio(StreamKind::Underrun);
    input.ring.push(at(base, 1, Fault::Dropped)).unwrap();
    audio.ring.push(at(base, 2, underrun)).unwrap();
    faults.drain();
    assert_eq!(faults.last(), Some(underrun));
    assert!(faults.rings.iter().all(|ring| ring.faults.is_empty()));
}

#[test]
fn equal_stamps_keep_drain_order() {
    let base = Instant::now();
    let mut faults = Faults::new(4);
    let mut audio = faults.ring();
    let mut input = faults.ring();
    audio.ring.push(at(base, 1, Fault::Dropped)).unwrap();
    input
        .ring
        .push(at(base, 1, Fault::OutputAudio(StreamKind::Underrun)))
        .unwrap();
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::OutputAudio(StreamKind::Underrun))
    );
}

#[test]
fn a_fault_stamped_earlier_does_not_replace_the_last() {
    let base = Instant::now();
    let mut faults = Faults::new(4);
    let mut audio = faults.ring();
    let mut input = faults.ring();
    audio.ring.push(at(base, 2, Fault::Dropped)).unwrap();
    faults.drain();
    input
        .ring
        .push(at(base, 1, Fault::OutputAudio(StreamKind::Underrun)))
        .unwrap();
    faults.drain();
    assert_eq!(faults.last(), Some(Fault::Dropped));
}

#[test]
fn a_full_ring_counts_each_fault_it_loses() {
    let mut faults = Faults::new(1);
    let mut audio = faults.ring();
    let mut input = faults.ring();
    audio.push(Fault::Dropped);
    audio.push(Fault::Dropped);
    audio.push(Fault::Dropped);
    input.push(Fault::Dropped);
    input.push(Fault::Dropped);
    faults.drain();
    assert_eq!(faults.lost(), 3);
    audio.push(Fault::Dropped);
    faults.drain();
    assert_eq!(faults.lost(), 3);
}

#[test]
fn a_fault_is_plain_data() {
    fn copy<T: Copy + Send>() {}
    copy::<Fault>();
    copy::<Stamped>();
}
