use super::*;

fn muted(on: bool) -> (Arc<AtomicBool>, Mute) {
    let flag = Arc::new(AtomicBool::new(on));
    let mute = Mute::new(Arc::clone(&flag), 4);
    (flag, mute)
}

#[test]
fn unmuted_it_leaves_the_output_alone() {
    let (_, mut mute) = muted(false);
    let mut out = [0.5; 6];
    mute.apply(&mut out, 2);
    assert_eq!(out, [0.5; 6]);
}

#[test]
fn muting_fades_each_frame_down_then_holds_silence() {
    let (flag, mut mute) = muted(false);
    flag.store(true, Ordering::Relaxed);
    let mut out = [1.0; 6];
    mute.apply(&mut out, 1);
    assert_eq!(out, [0.75, 0.5, 0.25, 0.0, 0.0, 0.0]);
    let mut out = [1.0; 4];
    mute.apply(&mut out, 2);
    assert_eq!(out, [0.0; 4]);
}

#[test]
fn a_ramp_carries_across_buffers_and_steps_whole_frames() {
    let (flag, mut mute) = muted(false);
    flag.store(true, Ordering::Relaxed);
    let mut out = [1.0; 4];
    mute.apply(&mut out, 2);
    assert_eq!(out, [0.75, 0.75, 0.5, 0.5]);
    let mut out = [1.0; 4];
    mute.apply(&mut out, 2);
    assert_eq!(out, [0.25, 0.25, 0.0, 0.0]);
}

#[test]
fn unmuting_fades_each_frame_back_up() {
    let (flag, mut mute) = muted(true);
    mute.gain = 0.0;
    flag.store(false, Ordering::Relaxed);
    let mut out = [1.0; 6];
    mute.apply(&mut out, 1);
    assert_eq!(out, [0.25, 0.5, 0.75, 1.0, 1.0, 1.0]);
}

#[test]
fn unmuting_mid_fade_turns_back_from_where_it_was() {
    let (flag, mut mute) = muted(false);
    flag.store(true, Ordering::Relaxed);
    let mut out = [1.0; 2];
    mute.apply(&mut out, 1);
    flag.store(false, Ordering::Relaxed);
    let mut out = [1.0; 3];
    mute.apply(&mut out, 1);
    assert_eq!(out, [0.75, 1.0, 1.0]);
}
