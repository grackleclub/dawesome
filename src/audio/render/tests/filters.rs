use super::*;

// the flat instrument's wave sits above zero, so a highpass, which
// removes that offset, must leave the output quieter on average
#[test]
fn filter_shapes_player_output() {
    let level = |filter: Option<Filter>| {
        let mut player = player(flat_instrument())
            .with_effects(filter.into_iter().map(Link::Filter).collect(), BUDGET);
        let out: Vec<f32> = (0..64).map(|_| player.next()).collect();
        out[32..].iter().map(|y| y.abs()).sum::<f32>()
    };
    let highpass = Filter {
        kind: Kind::Highpass,
        cutoff: 20000.0, // clamps just below Nyquist
        damping: core::f32::consts::SQRT_2,
        root: 1.0,
        cutoff_mod: None,
        glide: std::time::Duration::from_millis(5),
    };
    let (dry, wet) = (level(None), level(Some(highpass)));
    assert!(wet < dry, "filtered {wet} is not below unfiltered {dry}");
}

/// A live player at 48 kHz whose lowpass at 1000 Hz is moved by an
/// LFO with `cycle`, at one entry per sample.
fn swept_filter(cycle: Vec<f32>, depth: f32, unit: Unit) -> (rtrb::Producer<Event>, Player) {
    let (tx, rx) = rtrb::RingBuffer::new(4);
    let lowpass = Filter {
        kind: Kind::Lowpass,
        cutoff: 1000.0,
        damping: core::f32::consts::SQRT_2,
        root: 1.0,
        cutoff_mod: Some(CutoffMod {
            lfo: Lfo {
                rate: 48000.0 / cycle.len() as f32,
                cycle,
                depth,
            },
            unit,
        }),
        glide: std::time::Duration::from_millis(5),
    };
    let player = Player::new(live(vec![flat_instrument()], rx), freqs(), 48000.0)
        .with_effects(vec![Link::Filter(lowpass)], BUDGET);
    (tx, player)
}

fn cutoff(player: &Player) -> f32 {
    player.effects.cutoff().unwrap()
}

#[test]
fn cutoff_mod_moves_the_cutoff_in_its_unit_and_glides() {
    for (cycle, depth, unit, want) in [
        (vec![-1.0, -1.0], 300.0, Unit::Hz, 700.0),
        (vec![1.0, 1.0], 1.0, Unit::Octaves, 2000.0),
    ] {
        let (_tx, mut player) = swept_filter(cycle, depth, unit);
        player.next();
        let first = cutoff(&player);
        assert!((first - 1000.0).abs() < 50.0, "{unit:?} jumped to {first}");
        for _ in 0..48000 {
            player.next();
        }
        let settled = cutoff(&player);
        assert!(
            (settled - want).abs() < 1.0,
            "{unit:?} settled at {settled}"
        );
    }
}

#[test]
fn a_note_on_does_not_restart_the_cutoff_lfo() {
    let cycle = vec![0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5];
    let (_quiet_tx, mut quiet) = swept_filter(cycle.clone(), 1.0, Unit::Octaves);
    let (mut tx, mut played) = swept_filter(cycle, 1.0, Unit::Octaves);
    for i in 0..64 {
        if i == 13 {
            tx.push(on(1)).unwrap();
        }
        quiet.next();
        played.next();
        assert_eq!(cutoff(&quiet), cutoff(&played), "sample {i}");
    }
}

#[test]
fn muting_a_voice_lasts_until_its_mute_settles_open() {
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let lowpass = Filter {
        kind: Kind::Lowpass,
        cutoff: 1.0,
        damping: core::f32::consts::SQRT_2,
        root: 1.0,
        cutoff_mod: None,
        glide: std::time::Duration::from_millis(5),
    };
    // a second at 4 Hz is four frames
    let mut player = player(flat_instrument())
        .with_effects(vec![Link::Filter(lowpass)], BUDGET)
        .with_voice_mutes(vec![Arc::clone(&flag)], std::time::Duration::from_secs(1));
    let mut out = [0.0f32; 8];
    fill(&mut out, 1, &mut player);
    assert!(player.muting);
    flag.store(false, std::sync::atomic::Ordering::Relaxed);
    // the first buffer fades back in; the next finds the mute settled open
    fill(&mut out, 1, &mut player);
    assert!(player.muting);
    fill(&mut out, 1, &mut player);
    assert!(!player.muting);
}
