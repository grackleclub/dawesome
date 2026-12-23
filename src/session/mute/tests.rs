use super::*;

#[test]
fn a_voice_flag_is_shared_with_the_callback() {
    let mutes = Mutes::new(2);
    let voices = mutes.voices();
    mutes.set_voice(1, true);
    assert!(!voices[0].load(Ordering::Relaxed));
    assert!(voices[1].load(Ordering::Relaxed));
    mutes.set_voice(1, false);
    assert!(!voices[1].load(Ordering::Relaxed));
}

#[test]
fn the_out_flag_is_shared() {
    let mutes = Mutes::new(0);
    let out = mutes.out();
    mutes.set_out(true);
    assert!(out.load(Ordering::Relaxed));
}
