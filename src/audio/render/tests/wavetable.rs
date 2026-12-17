use super::*;

/// Frames that each hold one level, so a read at any phase shows the
/// blend directly.
fn table(levels: &[f32], slopes: Vec<Vec<f32>>, position: f32) -> Instrument {
    table_parts(levels, slopes, position).build()
}

fn table_parts(levels: &[f32], slopes: Vec<Vec<f32>>, position: f32) -> Parts {
    Parts {
        wave: Wavetable {
            frames: levels.iter().flat_map(|&level| [level; 4]).collect(),
            points: 4,
            slopes,
            position,
            position_mod: None,
        },
        ..parts()
    }
}

/// Two frames a blend apart, swept by an LFO whose cycle reads
/// 0, 0.5, 1, -1 at one entry per sample.
fn swept(voice_count: usize) -> Pool {
    let mut parts = table_parts(&[0.0, 1.0], vec![], 0.5);
    parts.voice_count = voice_count;
    parts.wave.position_mod = Some(Lfo {
        cycle: vec![0.0, 0.5, 1.0, -1.0],
        rate: 1.0,
        depth: 0.5,
    });
    Pool::new(Arc::new(parts.build()))
}

fn start(pool: &mut Pool, slot: usize, pitch: u8) {
    pool.voices[slot] = Some(Voice {
        note: Note::new(Arc::clone(&pool.instrument), 1.0, 1.0, 4.0, None),
        pitch,
        age: 0,
    });
}

fn mix(pool: &Pool, slot: usize) -> f32 {
    pool.voices[slot].as_ref().unwrap().note.mix
}

#[test]
fn an_lfo_moves_a_note_through_the_table() {
    let mut pool = swept(1);
    start(&mut pool, 0, 60);
    // position 0.5 + 0.5 × (0, 0.5, 1): the blend follows each sample
    let got: Vec<f32> = (0..3)
        .map(|_| {
            pool.next();
            mix(&pool, 0)
        })
        .collect();
    assert_eq!(got, [0.5, 0.75, 1.0]);
}

#[test]
fn every_note_starts_its_own_sweep() {
    let mut pool = swept(2);
    start(&mut pool, 0, 60);
    pool.next();
    pool.next();
    // the second note starts two samples after the first
    start(&mut pool, 1, 64);
    pool.next();
    assert_eq!(
        mix(&pool, 1),
        0.5,
        "the new note is at the start of its sweep"
    );
    assert_eq!(mix(&pool, 0), 1.0, "the first note kept its own place");
}

#[test]
fn a_table_sounds_its_end_frames_at_position_0_and_1() {
    assert_eq!(note(table(&[0.2, 0.8], vec![], 0.0)).wave(), 0.2);
    assert_eq!(note(table(&[0.2, 0.8], vec![], 1.0)).wave(), 0.8);
}

#[test]
fn a_table_blends_linearly_with_no_slopes() {
    let level = note(table(&[0.2, 0.8], vec![], 0.5)).wave();
    assert!((level - 0.5).abs() < 1e-6, "{level}");
}

#[test]
fn a_slope_shapes_the_blend() {
    // t squared at three points: halfway along is a quarter of the way
    let level = note(table(&[0.0, 1.0], vec![vec![0.0, 0.25, 1.0]], 0.5)).wave();
    assert!((level - 0.25).abs() < 1e-6, "{level}");
}

#[test]
fn a_position_picks_the_transition_it_falls_in() {
    // three frames make two transitions; 0.75 is halfway through the second
    let level = note(table(&[0.0, 0.4, 1.0], vec![], 0.75)).wave();
    assert!((level - 0.7).abs() < 1e-6, "{level}");
}

#[test]
fn wave_interpolates_and_wraps() {
    let mut note = note(instrument());

    note.phase = 0.0;
    assert_eq!(note.wave(), 0.0);

    note.phase = 0.125; // halfway between wave[0] and wave[1]
    assert_eq!(note.wave(), 0.5);

    note.phase = 0.25;
    assert_eq!(note.wave(), 1.0);

    note.phase = 0.875; // halfway from wave[3] back around to wave[0]
    assert_eq!(note.wave(), -0.5);
}
