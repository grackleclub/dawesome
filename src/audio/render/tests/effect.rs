use super::*;
use crate::audio::effect::{Chain, Effect, Link, Slot, Stopped};

/// Adds `add` to `good` samples, then stops.
struct Adds {
    add: f32,
    good: usize,
    armed: Arc<std::sync::atomic::AtomicUsize>,
}

fn adds(add: f32, good: usize) -> Box<Adds> {
    Box::new(Adds {
        add,
        good,
        armed: Arc::default(),
    })
}

impl Effect for Adds {
    fn arm(&mut self, _: Duration) {
        self.armed
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn next(&mut self, x: f32) -> Result<f32, Stopped> {
        if self.good == 0 {
            return Err(Stopped::Raised);
        }
        self.good -= 1;
        Ok(x + self.add)
    }
}

fn chain(effects: Vec<Box<dyn Effect>>, budget: Duration, rate: f32) -> Chain {
    Chain::new(
        effects.into_iter().map(Link::Custom).collect(),
        budget,
        rate,
    )
}

/// `input` through `chain`, as one callback.
fn through(chain: &mut Chain, input: &[f32]) -> Vec<f32> {
    chain.arm();
    input.iter().map(|&x| chain.next(x)).collect()
}

fn stopped(chain: &Chain) -> Vec<Option<Stopped>> {
    chain.stopped().collect()
}

fn close(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len());
    for (got, want) in got.iter().zip(want) {
        assert!((got - want).abs() < 1e-6, "{got} is not {want}");
    }
}

#[test]
fn the_effect_runs_on_every_frame_of_the_sum() {
    let mut player =
        player(flat_instrument()).with_effects(vec![Link::Custom(adds(-0.25, usize::MAX))], BUDGET);
    let mut out = [0.0f32; 8];
    fill(&mut out, 2, &mut player);

    assert_eq!(out, [0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75]);
    assert_eq!(player.effects_stopped().collect::<Vec<_>>(), [None]);
}

// at the tests' 4 Hz the fade is shorter than one sample
#[test]
fn a_stopped_effect_plays_dry_and_says_why() {
    let mut player =
        player(flat_instrument()).with_effects(vec![Link::Custom(adds(-0.25, 1))], BUDGET);
    let mut out = [0.0f32; 8];
    fill(&mut out, 2, &mut player);

    assert_eq!(out, [0.0, 0.0, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0]);
    assert_eq!(
        player.effects_stopped().collect::<Vec<_>>(),
        [Some(Stopped::Raised)]
    );
}

// the sum reaches the effect before the clamp, so one that turns a loud
// sum down keeps it from clipping
#[test]
fn the_effect_is_fed_the_sum_before_it_is_clamped() {
    let mut player = player(flat_instrument()).with_effects(
        vec![Link::Custom(adds(2.0, 1)), Link::Custom(adds(-2.0, 1))],
        BUDGET,
    );
    let mut out = [0.0f32; 1];
    let tally = fill(&mut out, 1, &mut player);

    assert_eq!(out, [0.25]);
    assert_eq!(tally.clipped, 0);
}

#[test]
fn an_effect_past_full_scale_is_clamped_and_counted() {
    let mut player =
        player(flat_instrument()).with_effects(vec![Link::Custom(adds(2.0, usize::MAX))], BUDGET);
    let mut out = [0.0f32; 4];
    let tally = fill(&mut out, 2, &mut player);

    assert_eq!(out, [CLIP; 4]);
    assert_eq!(tally.clipped, 2);
    assert_eq!(tally.peak, 2.5);
}

// 5 ms at 1 kHz is five samples
#[test]
fn what_the_effect_added_fades_out() {
    let mut slot = Slot::new(adds(0.5, 2), 1000.0);
    let out: Vec<f32> = (0..9).map(|_| slot.next(0.0)).collect();

    close(&out, &[0.5, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0, 0.0, 0.0]);
}

#[test]
fn the_fade_carries_into_the_next_buffer() {
    let mut chain = chain(vec![adds(0.5, 1)], BUDGET, 1000.0);

    close(&through(&mut chain, &[0.0; 3]), &[0.5, 0.4, 0.3]);
    close(&through(&mut chain, &[0.0; 4]), &[0.2, 0.1, 0.0, 0.0]);
}

#[test]
fn the_effect_is_armed_once_a_buffer_until_it_stops() {
    let effect = adds(0.0, 3);
    let armed = Arc::clone(&effect.armed);
    let mut chain = chain(vec![effect], BUDGET, 1000.0);
    for _ in 0..4 {
        through(&mut chain, &[0.0; 2]);
    }

    // one buffer of good samples, then the one it stops in
    assert_eq!(armed.load(std::sync::atomic::Ordering::Relaxed), 2);
}

#[test]
fn each_effect_is_fed_the_one_before_it() {
    let mut chain = chain(
        vec![adds(0.25, usize::MAX), adds(0.5, usize::MAX)],
        BUDGET,
        1000.0,
    );

    assert_eq!(through(&mut chain, &[0.0; 2]), [0.75, 0.75]);
}

#[test]
fn a_stopped_effect_passes_its_input_to_the_next() {
    let mut chain = chain(vec![adds(0.25, 0), adds(0.5, usize::MAX)], BUDGET, 1.0);

    assert_eq!(through(&mut chain, &[0.0; 2]), [0.5, 0.5]);
    assert_eq!(stopped(&chain), [Some(Stopped::Raised), None]);
}

// a NaN from upstream is not the effect's doing
#[test]
fn a_sample_that_is_not_finite_goes_around_the_effect() {
    let mut chain = chain(vec![adds(0.25, usize::MAX)], BUDGET, 1000.0);
    let out = through(&mut chain, &[f32::NAN, 0.0]);

    assert!(out[0].is_nan());
    assert_eq!(out[1], 0.25);
    assert_eq!(stopped(&chain), [None]);
}

fn lua(name: &str) -> Box<dyn Effect> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/live")
        .join(format!("{name}.lua"));
    let source = std::fs::read_to_string(&path).unwrap();
    crate::script::effect(&source, name, 48_000.0).unwrap()
}

#[test]
fn fill_through_a_lua_effect_never_allocates() {
    let mut player = player(flat_instrument()).with_effects(vec![Link::Custom(lua("svf"))], BUDGET);
    let mut out = [0.0f32; 8];
    let info = allocation_counter::measure(|| {
        for _ in 0..16 {
            fill(&mut out, 2, &mut player);
        }
    });

    assert_eq!(info.count_total, 0);
    assert_eq!(player.effects_stopped().collect::<Vec<_>>(), [None]);
}

// spin.lua never returns from a sample above 2
#[test]
fn a_lua_effect_that_never_returns_leaves_the_buffer_dry() {
    let mut chain = chain(vec![lua("spin")], Duration::from_millis(2), 1000.0);
    let start = std::time::Instant::now();
    let out = through(&mut chain, &[0.5, 3.0, 0.5, 0.5]);

    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(stopped(&chain), [Some(Stopped::OverBudget)]);
    assert_eq!(out, [0.5, 3.0, 0.5, 0.5]);
}

// spin.lua spends the whole budget, so the reverb after it gets none
#[test]
fn an_effect_that_spends_the_budget_stops_those_after_it() {
    let mut chain = chain(
        vec![lua("spin"), lua("reverb")],
        Duration::from_millis(2),
        1000.0,
    );
    through(&mut chain, &[3.0; 8]);

    assert_eq!(stopped(&chain), [Some(Stopped::OverBudget); 2]);
}
