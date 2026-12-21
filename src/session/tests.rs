use std::collections::HashMap;
use std::time::Duration;

use super::*;
use crate::input::keyboard::Kind;
use crate::spec::{Key, Keymap};
use crate::tree::{Column, Edge, Node, Role, Topology};

mod menu;
pub(crate) mod mode;

pub(crate) fn model() -> Model {
    let keymap = Keymap {
        notes: HashMap::from([('a', 60)]),
        name: None,
        octave_up: vec![Key::Char('=')],
        octave_down: vec![],
        stop: vec![],
        scope: vec![Key::Tab],
        page_up: vec![Key::PageUp],
        page_down: vec![Key::PageDown],
        scroll_top: vec![Key::Home],
        scroll_end: vec![Key::End],
        scene: vec![Key::Ctrl('s')],
        menu_up: vec![Key::Up, Key::Char('k')],
        menu_down: vec![Key::Down, Key::Char('j')],
        menu_pick: vec![Key::Enter],
        menu_close: vec![Key::Esc],
        help: vec![Key::Char('?')],
        normal: Default::default(),
        quit: vec![Key::Char('q')],
        quit_now: vec![Key::Ctrl('c'), Key::Ctrl('d')],
        gate: Duration::ZERO,
        autorepeat: Duration::ZERO,
        doubletap: Duration::ZERO,
        velocity: 100,
        octave: 0,
        octave_low: 0,
        octave_high: 1,
        instruments: vec![0],
    };
    let mut model = Model::new(
        Keyboard::new(keymap, Gating::Held),
        crate::spec::Freqs::unchecked([0.0; 128]),
        crate::spec::Names::new(Vec::new()),
        Selection {
            stream: 0,
            pick: Pick::Mix,
        },
        vec![2, 2],
        4,
        topology(),
    );
    // playing the voice, as `launch` leaves it
    model.launch(&crate::script::config_defaults().tui);
    model.menu = Menu {
        count: 3,
        current: Some(0),
        ..Menu::default()
    };
    model
}

/// A keyboard into one voice, tapped at stream 0, through the sum to the
/// output at stream 1.
fn topology() -> Topology {
    let node = |column, role, stream| Node {
        column,
        role,
        label: String::new(),
        device: None,
        filter: None,
        stream,
    };
    let edge = |from, to| Edge {
        from,
        to,
        muted: false,
    };
    Topology {
        nodes: vec![
            node(Column::In, Role::Keyboard, None),
            node(Column::Voice, Role::Instrument(0), Some(0)),
            node(Column::Sum, Role::Sum, None),
            node(Column::Out, Role::Output, Some(1)),
        ],
        edges: vec![edge(0, 1), edge(1, 2), edge(2, 3)],
    }
}

fn key(ch: char, ctrl: bool) -> Msg {
    Msg::Key(
        Stroke {
            key: Key::Char(ch),
            kind: Kind::Press,
            ctrl,
        },
        read(),
    )
}

// one instant for every key, so a test can name the trigger it expects
fn read() -> Instant {
    static READ: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *READ.get_or_init(Instant::now)
}

fn send(model: &mut Model, msg: Msg) -> Vec<Cmd> {
    let mut cmds = Vec::new();
    let _ = model.update(msg, &mut Vec::new(), &mut cmds);
    cmds
}

fn quits(model: &mut Model, msg: Msg) -> bool {
    model
        .update(msg, &mut Vec::new(), &mut Vec::new())
        .is_break()
}

#[test]
fn the_scope_key_moves_the_scope() {
    let mut model = model();
    model.mode = Mode::Normal;
    let tab = Msg::Key(
        Stroke {
            key: Key::Tab,
            kind: Kind::Press,
            ctrl: false,
        },
        read(),
    );
    assert!(send(&mut model, tab).is_empty());
    assert_eq!(model.scope.pick, Pick::Channel(0));
    assert_eq!(model.glance().scope, model.scope);
}

#[test]
fn a_note_key_plays() {
    let mut model = model();
    assert_eq!(
        send(&mut model, key('a', false)),
        vec![Cmd::Play(
            Event::NoteOn {
                instrument: 0,
                note: 60,
                velocity: 100,
                root: None,
            },
            Origin::Key { read: read() },
        )]
    );
}

#[test]
fn a_drawn_frame_is_counted() {
    let (_, _, records) = audio::timing(1, 1, 1);
    let mut timing = Timing {
        latency: Latency::new(Duration::from_secs(5)),
        requested: None,
        records,
    };
    timing.drawn(Instant::now());
    assert_eq!(timing.latency.view.per_second(), 1);
}

#[test]
fn a_key_closes_help_and_still_plays() {
    let mut model = model();
    send(&mut model, key('?', false));
    assert!(model.help);
    assert_eq!(send(&mut model, key('a', false)).len(), 1);
    assert!(!model.help);
}

#[test]
fn a_key_closes_help_and_still_moves_the_octave() {
    let mut model = model();
    send(&mut model, key('?', false));
    send(&mut model, key('=', false));
    assert!(!model.help);
    assert_eq!(model.keyboard.octave(), (1, false));
}

#[test]
fn the_help_key_keeps_help_up() {
    let mut model = model();
    send(&mut model, key('?', false));
    send(&mut model, key('?', false));
    assert!(model.help);
}

#[test]
fn a_release_leaves_help_up() {
    let mut model = model();
    send(&mut model, key('a', false));
    send(&mut model, key('?', false));
    let release = Msg::Key(
        Stroke {
            key: Key::Char('a'),
            kind: Kind::Release,
            ctrl: false,
        },
        read(),
    );
    assert_eq!(send(&mut model, release).len(), 1, "the note still ends");
    assert!(model.help);
}

#[test]
fn the_quit_key_asks_and_y_quits() {
    let mut model = model();
    assert!(!quits(&mut model, key('q', false)));
    assert!(model.glance().asking);
    assert!(quits(&mut model, key('y', false)));
}

#[test]
fn any_other_key_cancels_the_quit_prompt_and_does_nothing_else() {
    let mut model = model();
    send(&mut model, key('q', false));
    assert_eq!(send(&mut model, key('a', false)), vec![]);
    assert!(!model.asking);
    assert_eq!(send(&mut model, key('a', false)).len(), 1);
}

#[test]
fn quit_now_quits_from_the_prompt() {
    let mut model = model();
    send(&mut model, key('q', false));
    assert!(quits(&mut model, key('d', true)));
}

#[test]
fn ctrl_c_quits_with_or_without_the_overlay() {
    let mut model = model();
    assert!(quits(&mut model, key('c', true)));
    send(&mut model, key('?', false));
    assert!(quits(&mut model, key('c', true)));
}

#[test]
fn input_never_allocates_and_reports_a_full_queue() {
    let mut fixed = model();
    // a zero gate is due at the next tick
    fixed.keyboard = Keyboard::new(fixed.keyboard.keymap().clone(), Gating::Fixed);
    for model in [model(), fixed] {
        never_allocates(model);
    }
}

fn never_allocates(model: Model) {
    let (tx, _events) = rtrb::RingBuffer::new(1);
    let (mut stamps, _, _) = audio::timing(1, 1, 1);
    let mut faults = Faults::new(1);
    let stats = Arc::new(Stats::default());
    let mut input = Input::new(
        model,
        Ring {
            tx,
            stamps: stamps.remove(0),
            stats: Arc::clone(&stats),
            faults: faults.ring(),
            labels: Arc::from([]),
            from: crate::input::Source::Keyboard,
        },
    );
    let release = Msg::Key(
        Stroke {
            key: Key::Char('a'),
            kind: Kind::Release,
            ctrl: false,
        },
        read(),
    );
    let info = allocation_counter::measure(|| {
        // the note-on fills the queue, so its note-off is dropped,
        // from the release when Held and the tick when Fixed
        let _ = input.update(key('a', false));
        let _ = input.update(release);
        let _ = input.update(Msg::Tick);
        let _ = input.update(key('?', false));
    });
    assert_eq!(info.count_total, 0);
    assert_eq!(stats.snapshot().dropped, 1);
    faults.drain();
    assert_eq!(faults.last(), Some(Fault::Dropped));
}

#[test]
fn input_can_be_owned_by_another_thread() {
    fn send<T: Send>() {}
    send::<Input>();
}

#[test]
fn the_glance_shows_what_a_key_changed() {
    let mut model = model();
    let before = model.glance();
    send(&mut model, key('a', false));
    let after = model.glance();
    assert_eq!(after.sounding, Some(60));
    assert_eq!(after.last_key, Some('a'));
    assert_ne!(before, after);
    send(&mut model, key('?', false));
    assert!(model.glance().help);
}

fn config(channel: usize) -> Config {
    let mut config = crate::script::config_defaults();
    config.input.audio.channel = channel;
    config
}

fn streams() -> Vec<Stream> {
    let (_, tee) = audio::tee(4, 2);
    vec![
        Stream::missing("input.audio", 48_000.0),
        Stream::new("output.audio", 48_000.0, tee),
    ]
}

#[test]
fn a_missing_input_audio_can_still_be_the_source() {
    let mut config = config(0);
    config.tui.source_stream = StreamName::InputAudio;
    config.tui.source_channel = 2;
    let selection = selection(&config, &streams()).unwrap();
    assert_eq!(
        selection,
        Selection {
            stream: 0,
            pick: Pick::Mix
        }
    );
}

const TWO_VOICES_ONE_KEYBOARD: &str = "
local keys = daw.input.keyboard({})
keys:connect(daw.instrument({ name = \"lead\" }))
keys:connect(daw.instrument({ name = \"pluck\" }))
return daw.scene({ input = { keys } })
";

fn wired(audio_in: bool) -> (Vec<Stream>, Topology) {
    let scene = crate::script::load_source(TWO_VOICES_ONE_KEYBOARD, "scene.lua", 48_000).unwrap();
    let (_, output) = audio::tee(4, 2);
    let (tees, pools) = pools(&scene, 48_000.0, 4);
    assert_eq!(tees.len(), 2);
    let heard = Stream::missing(StreamName::InputAudio.name(), 48_000.0);
    let output = Stream::new(StreamName::OutputAudio.name(), 48_000.0, output);
    wire(&scene, audio_in, "device", [heard, output], pools)
}

fn stream_of(topology: &Topology, label: &str) -> Option<usize> {
    topology
        .nodes
        .iter()
        .find(|n| n.label == label)
        .unwrap()
        .stream
}

#[test]
fn a_session_lists_a_stream_per_instrument() {
    let (streams, topology) = wired(false);
    let names: Vec<_> = streams.iter().map(|s| s.name.to_string()).collect();
    assert_eq!(names, ["input.audio", "output.audio", "lead", "pluck"]);
    assert_eq!(streams[2].channels(), 1);
    assert_eq!(stream_of(&topology, "lead"), Some(2));
    assert_eq!(stream_of(&topology, "pluck"), Some(3));
    assert_eq!(stream_of(&topology, "device"), Some(1));
}

#[test]
fn an_open_input_taps_the_through_node_at_stream_zero() {
    let (_, topology) = wired(true);
    assert_eq!(stream_of(&topology, "through"), Some(0));
    assert_eq!(stream_of(&topology, "lead"), Some(2));
}

#[test]
fn the_input_audio_meter_reads_its_channel_or_the_loudest() {
    assert_eq!(meter_channel(&config(0), Some(2)).unwrap(), Channel::All);
    assert_eq!(meter_channel(&config(2), Some(2)).unwrap(), Channel::One(1));
}

#[test]
fn a_meter_channel_input_audio_lacks_is_named() {
    let error = meter_channel(&config(3), Some(2)).unwrap_err();
    assert!(
        matches!(
            error,
            Error::MeterChannel {
                channel: 3,
                channels: 2
            }
        ),
        "{error}"
    );
}

#[test]
fn with_no_input_audio_any_meter_channel_plays() {
    assert_eq!(meter_channel(&config(3), None).unwrap(), Channel::All);
}

#[test]
fn a_midi_event_is_stamped_with_its_arrival_and_a_full_ring_drops_it() {
    let (tx, mut events) = rtrb::RingBuffer::new(1);
    let (stamps, mut pushed) = rtrb::RingBuffer::new(1);
    let mut faults = Faults::new(1);
    let stats = Arc::new(Stats::default());
    let mut ring = Ring {
        tx,
        stamps,
        stats: Arc::clone(&stats),
        faults: faults.ring(),
        labels: Arc::from([]),
        from: crate::input::Source::Keyboard,
    };
    let on = Event::NoteOn {
        instrument: 0,
        note: 60,
        velocity: 90,
        root: None,
    };
    let origin = Origin::Midi { read: read() };
    let info = allocation_counter::measure(|| {
        ring.play(on, origin);
        ring.play(on, origin);
    });
    assert_eq!(info.count_total, 0);
    assert_eq!(events.pop(), Ok(on));
    assert_eq!(pushed.pop().map(|stamp| stamp.origin), Ok(origin));
    assert_eq!(stats.snapshot().dropped, 1);
    faults.drain();
    assert_eq!(faults.last(), Some(Fault::Dropped));
}

fn named(key: Key) -> Msg {
    Msg::Key(
        Stroke {
            key,
            kind: Kind::Press,
            ctrl: false,
        },
        read(),
    )
}

#[test]
fn line_keys_never_scroll_the_log() {
    let mut model = model();
    send(&mut model, Msg::Click(Target::Log, read()));
    assert!(model.on_log);
    send(&mut model, named(Key::Up));
    assert_eq!(model.glance().scroll, Scroll::default());
    send(&mut model, named(Key::Down));
    assert_eq!(model.glance().scroll, Scroll::default());
}

#[test]
fn the_wheel_moves_the_focused_log_a_line() {
    let mut model = model();
    send(&mut model, Msg::Click(Target::Log, read()));
    send(&mut model, Msg::Scroll(3));
    send(&mut model, Msg::Scroll(-1));
    assert_eq!(model.glance().scroll.lines, 2);
}

#[test]
fn a_jump_to_an_end_restarts_the_lines_after_it() {
    let mut model = model();
    send(&mut model, named(Key::PageUp));
    send(&mut model, named(Key::Home));
    assert_eq!(model.glance().scroll.jump, Jump::Top);
    assert_eq!(model.glance().scroll.lines, 0);
    send(&mut model, named(Key::PageDown));
    send(&mut model, named(Key::End));
    let scroll = model.glance().scroll;
    assert_eq!((scroll.jumps, scroll.jump, scroll.lines), (2, Jump::End, 0));
}

#[test]
fn a_new_device_gets_a_file_and_an_existing_one_is_kept() {
    let dir = crate::script::tests::TempDir::new("session-capture");
    let names = [
        "Arturia KeyStep 32:Arturia KeyStep 32 MIDI 1 20:0".to_string(),
        "Midi Through:Midi Through Port-0 14:0".to_string(),
    ];
    assert_eq!(capture(&dir, &names), ["device/arturia-keystep-32.lua"]);
    let file = dir.join("device").join("arturia-keystep-32.lua");
    std::fs::write(&file, "-- mine").unwrap();
    assert!(capture(&dir, &names).is_empty());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "-- mine");
}

/// A scene the TUI loads logs each diagnostic once, as the sink would,
/// leaving out what is logged where it happens.
#[test]
fn a_loaded_scene_logs_each_diagnostic() {
    let scene = crate::script::load_source(
        "daw.log.warn(\"loud\")\nlocal keys = daw.input.keyboard()\nreturn daw.scene({ input = { keys } })\n",
        "scene.lua",
        48000,
    )
    .unwrap();
    let events = crate::log::capture::captured(|| log_scene(&scene));
    let kinds: Vec<_> = events
        .iter()
        .filter(|e| e.target == crate::diagnostic::events::TARGET)
        .map(|e| e.field("kind"))
        .collect();
    assert_eq!(kinds, [Some("keyboard_unconnected")]);
}

#[test]
fn page_keys_scroll_the_shown_log_from_anywhere() {
    // launched: the debug pane shown, the log without focus
    let mut model = model();
    assert!(model.debug && !model.on_log);
    send(&mut model, named(Key::PageUp));
    assert_eq!(model.glance().scroll.lines, 4);
    send(&mut model, named(Key::Home));
    assert_eq!(model.glance().scroll.jump, Jump::Top);
    // with the pane hidden there is no log to page
    model.debug = false;
    send(&mut model, named(Key::PageUp));
    assert_eq!(model.glance().scroll.lines, 0);
}

#[test]
fn the_menu_answers_only_the_layouts_keys() {
    let mut model = model();
    let mut keymap = model.keyboard.keymap().clone();
    keymap.menu_down = vec![Key::Char('n')];
    keymap.menu_pick = vec![Key::Char('p')];
    keymap.menu_close = Vec::new();
    model.keyboard = Keyboard::new(keymap, Gating::Held);
    send(&mut model, key('s', true));
    // none of the usual keys is built in
    for usual in [Key::Down, Key::Char('j'), Key::Enter, Key::Esc] {
        assert!(!quits(&mut model, named(usual)));
        assert!(model.menu.open);
        assert_eq!(model.menu.cursor, 0);
    }
    send(&mut model, key('n', false));
    assert_eq!(model.menu.cursor, 1);
    assert!(quits(&mut model, key('p', false)));
    assert_eq!(model.menu.chosen, Some(1));
}
