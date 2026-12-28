use super::*;

#[test]
fn a_tapped_node_draws_what_it_shows_peak_first_and_hides_the_rest() {
    let case = Case::new(ONE_VOICE, false);
    let voice = &case.topology.nodes[case.node(Role::Instrument(0))];
    assert_eq!(monitors(voice, [true; Monitor::COUNT]), ORDER);
    assert_eq!(ORDER.first(), Some(&Monitor::Peak));
    assert_eq!(hidden(voice, [true; Monitor::COUNT]), []);

    let mut shown = [false; Monitor::COUNT];
    shown[Monitor::Tuner as usize] = true;
    shown[Monitor::Oscilloscope as usize] = true;
    assert_eq!(
        monitors(voice, shown),
        [Monitor::Oscilloscope, Monitor::Tuner]
    );
    assert_eq!(
        hidden(voice, shown),
        [Monitor::Peak, Monitor::Spectrum, Monitor::PeakHistory]
    );
}

#[test]
fn a_node_without_a_tap_draws_and_hides_no_monitor() {
    let case = Case::new(ONE_VOICE, false);
    let keys = &case.topology.nodes[case.node(Role::Keyboard)];
    assert_eq!(monitors(keys, [true; Monitor::COUNT]), []);
    assert_eq!(hidden(keys, [false; Monitor::COUNT]), []);
}
