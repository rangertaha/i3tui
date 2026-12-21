//! The loop's rules against a made-up clock and made-up input: no
//! terminal, no threads but the stress tests'.

use super::*;
use crate::run::{Application, Flow};

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use i3tui_data::waker::Waker;
use proptest::prelude::*;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};

struct Nothing;

impl i3tui_tiles::Components for Nothing {
    fn names(&self) -> Vec<String> {
        Vec::new()
    }

    fn default_name(&self) -> String {
        String::new()
    }

    fn title(&self, _: &str) -> Option<String> {
        None
    }

    fn create(
        &mut self,
        _: &str,
        _: Option<&serde_json::Value>,
    ) -> Option<Box<dyn i3tui_tiles::Component>> {
        None
    }
}

/// What happened, in the order it happened.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Entry {
    /// Something the screen shows changed.
    Change(Duration),
    Draw(Duration),
    /// Key `id` went into the queue at this turn.
    Queued(u32, u64),
    /// Key `id` was handed to the application at this turn.
    Handed(u32, u64),
}

/// What the made-up world shares between the loop's outside and the
/// application.
#[derive(Debug, Default)]
struct World {
    now: Duration,
    turn: u64,
    entries: Vec<Entry>,
    tick_panics: bool,
    draw_panics: bool,
    panicked: bool,
    saved: u32,
}

type Shared = Rc<RefCell<World>>;

fn now_of(world: &Shared) -> Duration {
    world.borrow().now
}

fn log(world: &Shared, entry: Entry) {
    world.borrow_mut().entries.push(entry);
}

/// A key: its id in the character.
fn key_of(id: u32) -> event::Event {
    let c = char::from_u32(0x4E00 + id).unwrap_or('x');
    event::Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE))
}

fn id_of(c: char) -> Option<u32> {
    u32::from(c).checked_sub(0x4E00)
}

/// The application: it logs what it is handed, and each key costs it
/// `cost` of the made-up clock.
struct Model {
    manager: i3tui_tiles::Manager,
    exiting: bool,
    world: Shared,
    waker: Waker,
    cost: Duration,
    save_panics: bool,
}

impl Application for Model {
    type App = i3tui_tiles::NoApp;

    fn manager(&mut self) -> &mut i3tui_tiles::Manager {
        &mut self.manager
    }

    fn event(&mut self, event: i3tui_tiles::Event, _: Instant) -> Flow {
        let mut world = self.world.borrow_mut();
        world.now += self.cost;
        let (now, turn) = (world.now, world.turn);
        if let i3tui_tiles::Event::Key(KeyEvent {
            code: KeyCode::Char(c),
            ..
        }) = event
        {
            match c {
                'q' => return Flow::Exit,
                'p' => {
                    world.panicked = true;
                    drop(world);
                    panic!("asked to panic");
                }
                _ => {
                    if let Some(id) = id_of(c) {
                        world.entries.push(Entry::Handed(id, turn));
                    }
                }
            }
        }
        world.entries.push(Entry::Change(now));
        Flow::Continue
    }

    fn tick(&mut self, _: Instant) -> bool {
        let mut world = self.world.borrow_mut();
        if world.tick_panics {
            world.panicked = true;
            drop(world);
            panic!("tick panicked");
        }
        false
    }

    fn minute(&mut self, clock: &str) {
        let now = now_of(&self.world);
        log(&self.world, Entry::Change(now));
        self.manager.set_clock(clock.to_owned());
    }

    fn exiting(&self) -> bool {
        self.exiting
    }

    fn exit(&mut self) {
        self.exiting = true;
    }

    fn save(&mut self) {
        let mut world = self.world.borrow_mut();
        world.saved += 1;
        if self.save_panics {
            world.panicked = true;
            drop(world);
            panic!("save panicked");
        }
    }

    fn waker(&self) -> Option<Waker> {
        Some(self.waker.clone())
    }
}

/// What the script does at its time.
#[derive(Debug, Clone)]
enum Act {
    /// This many keys at once (a paste, a held key).
    Keys(u16),
    Quit,
    PanicKey,
    Resize,
    Move(u16),
    /// Background work changed something, and wakes the loop.
    Change,
    /// A wake storm: background work changing things this many times.
    Changes(u16),
    /// This many panics on other threads.
    BackgroundPanics(u16),
    TickPanic,
    DrawPanic,
    Stop,
    Gone,
}

/// The loop's outside, made up: the clock moves only as the script and
/// the application say.
struct Sim {
    world: Shared,
    start: Instant,
    /// The wall clock's second the run starts at.
    second: u64,
    script: VecDeque<(Duration, Act)>,
    /// Input the terminal holds while the queue is full.
    backlog: VecDeque<(Option<u32>, event::Event)>,
    next_key: u32,
    waker: Waker,
    queue: Option<Arc<Queue>>,
    set_up: bool,
    hooked: bool,
    stop: bool,
    panics: Panics,
    background: usize,
    told: Vec<String>,
    most_held: usize,
    spins: u32,
    /// Times it was put back while a panic unwound: the real one would
    /// panic again setting the hook, and the process abort.
    restored_unwinding: u32,
}

impl Sim {
    fn act(&mut self, act: &Act, queue: &Queue) {
        let now = now_of(&self.world);
        match *act {
            Act::Keys(count) => {
                for _ in 0..count {
                    let id = self.next_key;
                    self.next_key += 1;
                    self.backlog.push_back((Some(id), key_of(id)));
                }
            }
            Act::Quit | Act::PanicKey => {
                let c = if matches!(act, Act::Quit) { 'q' } else { 'p' };
                let key = KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
                self.backlog.push_back((None, event::Event::Key(key)));
            }
            Act::Move(column) => {
                let mouse = MouseEvent {
                    kind: MouseEventKind::Moved,
                    column,
                    row: 0,
                    modifiers: KeyModifiers::NONE,
                };
                self.backlog.push_back((None, event::Event::Mouse(mouse)));
            }
            Act::Resize => {
                assert_eq!(queue.offer(event::Event::Resize(80, 24)), Offered::Taken);
                log(&self.world, Entry::Change(now));
            }
            Act::Change => {
                log(&self.world, Entry::Change(now));
                self.waker.wake();
            }
            Act::Changes(count) => {
                for _ in 0..count {
                    log(&self.world, Entry::Change(now));
                    self.waker.wake();
                }
            }
            Act::BackgroundPanics(count) => {
                for _ in 0..count {
                    self.background += 1;
                    self.panics.keep(format!("background {}", self.background));
                }
            }
            Act::TickPanic => self.world.borrow_mut().tick_panics = true,
            Act::DrawPanic => self.world.borrow_mut().draw_panics = true,
            Act::Stop => self.stop = true,
            Act::Gone => queue.gone(),
        }
    }

    /// Hands the queue what the terminal holds, while it has room.
    fn feed(&mut self, queue: &Queue) {
        while let Some((id, event)) = self.backlog.front().cloned() {
            match queue.offer(event) {
                Offered::Taken => {
                    self.backlog.pop_front();
                    if let Some(id) = id {
                        let turn = self.world.borrow().turn;
                        log(&self.world, Entry::Queued(id, turn));
                    }
                }
                Offered::Full | Offered::Closed => break,
            }
        }
        self.most_held = self.most_held.max(queue.len());
    }
}

impl Outside<Model> for Sim {
    fn hook(&mut self) {
        self.hooked = true;
    }

    fn set_up(&mut self) -> io::Result<()> {
        self.set_up = true;
        Ok(())
    }

    fn listen(&mut self, queue: Arc<Queue>) {
        self.queue = Some(queue);
    }

    fn stop(&self) -> bool {
        self.stop
    }

    fn now(&self) -> Instant {
        self.start + now_of(&self.world)
    }

    fn clock(&self, _: i3tui_theme::Zone) -> (String, Duration) {
        let millis =
            u64::try_from(now_of(&self.world).as_millis()).unwrap_or(u64::MAX) + self.second * 1000;
        let minutes = millis / 60_000;
        let clock = format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60);
        (clock, Duration::from_millis(60_000 - millis % 60_000))
    }

    fn draw(&mut self, _: &mut Model) -> io::Result<()> {
        let mut world = self.world.borrow_mut();
        if world.draw_panics {
            world.panicked = true;
            drop(world);
            panic!("draw panicked");
        }
        let now = world.now;
        world.entries.push(Entry::Draw(now));
        Ok(())
    }

    fn copy(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn browse(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn wait(&mut self, queue: &Queue, timeout: Duration, heed_wake: bool) {
        let deadline = {
            let mut world = self.world.borrow_mut();
            world.turn += 1;
            if world.turn > 100_000 {
                // A loop that never sleeps: ended, for the checks to see.
                self.stop = true;
            }
            world.now + timeout
        };
        loop {
            self.feed(queue);
            if queue.ready(heed_wake) {
                return;
            }
            match self.script.front() {
                Some((at, _)) if *at <= deadline => {
                    let Some((at, act)) = self.script.pop_front() else {
                        return;
                    };
                    {
                        let mut world = self.world.borrow_mut();
                        world.now = world.now.max(at);
                    }
                    self.act(&act, queue);
                }
                _ => {
                    if timeout.is_zero() {
                        self.spins += 1;
                    }
                    let mut world = self.world.borrow_mut();
                    world.now = world.now.max(deadline);
                    return;
                }
            }
        }
    }

    fn restore(&mut self) {
        self.restored_unwinding += u32::from(std::thread::panicking());
        self.set_up = false;
        self.hooked = false;
        self.told = self.panics.tell();
    }
}

/// The most a key may cost the application in these tests.
const MOST_COST: Duration = Duration::from_millis(5);

/// How late a draw may come after the change it shows: a frame, and
/// the keys handed in that turn.
const LATENCY: Duration = FRAME.saturating_add(DRAIN).saturating_add(MOST_COST);

struct Ran {
    world: World,
    sim: Sim,
    panicked: bool,
    outcome: Option<Result<(), RunError>>,
}

fn simulate(script: &[(u16, Act)], second: u64, cost: Duration, save_panics: bool) -> Ran {
    let world: Shared = Rc::default();
    let waker = Waker::default();
    let mut at = Duration::ZERO;
    let mut timed: VecDeque<(Duration, Act)> = script
        .iter()
        .map(|(gap, act)| {
            at += Duration::from_millis(u64::from(*gap));
            (at, act.clone())
        })
        .collect();
    timed.push_back((at + Duration::from_secs(2), Act::Stop));
    let mut sim = Sim {
        world: Rc::clone(&world),
        start: Instant::now(),
        second,
        script: timed,
        backlog: VecDeque::new(),
        next_key: 0,
        waker: waker.clone(),
        queue: None,
        set_up: false,
        hooked: false,
        stop: false,
        panics: Panics::new(),
        background: 0,
        told: Vec::new(),
        most_held: 0,
        spins: 0,
        restored_unwinding: 0,
    };
    let mut app = Model {
        manager: i3tui_tiles::Manager::new(i3tui_tiles::Config::default(), Box::new(Nothing)),
        exiting: false,
        world: Rc::clone(&world),
        waker,
        cost,
        save_panics,
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_with(&mut app, &mut sim)
    }));
    let panicked = outcome.is_err();
    drop(app);
    let world = std::mem::take(&mut *world.borrow_mut());
    Ran {
        world,
        sim,
        panicked,
        outcome: outcome.ok(),
    }
}

/// Every rule of the loop, held to one run.
fn check(ran: &Ran) -> Result<(), TestCaseError> {
    let Ran {
        world,
        sim,
        panicked,
        outcome,
    } = ran;
    let entries = &world.entries;
    // A panic always ends with everything put back.
    prop_assert_eq!(*panicked, world.panicked, "{:?}", outcome);
    prop_assert!(!sim.set_up, "the terminal left set up");
    prop_assert!(!sim.hooked, "the panic hook left in place");
    prop_assert_eq!(sim.restored_unwinding, 0, "put back while a panic unwound");
    prop_assert!(
        sim.queue.as_ref().is_some_and(|queue| queue.closed()),
        "the reader not told to stop"
    );
    prop_assert_eq!(world.saved, 1, "saved once");
    let kept = sim.background.min(Panics::MOST);
    let more = usize::from(sim.background > Panics::MOST);
    prop_assert_eq!(sim.told.len(), kept + more, "{:?}", sim.told);
    // The queue never holds more than its bound and its flags.
    prop_assert!(sim.most_held <= Queue::MOST + 3, "{}", sim.most_held);
    // No busy loop: never a turn that sleeps for nothing, never a draw
    // with nothing changed since the last.
    prop_assert_eq!(sim.spins, 0, "turns that slept no time");
    prop_assert!(world.turn <= 100_000, "the loop never rested");
    let mut since_draw = true;
    for entry in entries {
        match entry {
            Entry::Draw(at) => {
                prop_assert!(since_draw, "a draw at {:?} with nothing changed", at);
                since_draw = false;
            }
            Entry::Change(_) => since_draw = true,
            _ => {}
        }
    }
    // No lost wake: every change is drawn, soon, unless the run ended
    // first.
    let end = world.now;
    for (i, entry) in entries.iter().enumerate() {
        if let Entry::Change(at) = entry {
            let drawn = entries[i + 1..].iter().find_map(|entry| match entry {
                Entry::Draw(drawn) => Some(*drawn),
                _ => None,
            });
            match drawn {
                Some(drawn) => prop_assert!(
                    drawn <= *at + LATENCY,
                    "a change at {:?} drawn at {:?}",
                    at,
                    drawn
                ),
                None => prop_assert!(
                    *at + LATENCY > end || *panicked,
                    "a change at {:?} never drawn, the run over at {:?}",
                    at,
                    end
                ),
            }
        }
    }
    // Keys are handed in order, each within the bound of turns.
    let queued: Vec<(u32, u64)> = entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Queued(id, turn) => Some((*id, *turn)),
            _ => None,
        })
        .collect();
    let handed: Vec<(u32, u64)> = entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Handed(id, turn) => Some((*id, *turn)),
            _ => None,
        })
        .collect();
    for (at, (id, turn)) in queued.iter().enumerate() {
        prop_assert_eq!(
            *id,
            u32::try_from(at).unwrap_or(u32::MAX),
            "queued in order"
        );
        let _ = turn;
    }
    prop_assert!(handed.len() <= queued.len());
    for ((id, turn), (queued_id, queued_turn)) in handed.iter().zip(&queued) {
        prop_assert_eq!(id, queued_id, "handed out of order");
        prop_assert!(
            turn - queued_turn <= Queue::MOST as u64,
            "key {} waited {} turns",
            id,
            turn - queued_turn
        );
    }
    Ok(())
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        8 => (1_u16..4).prop_map(Act::Keys),
        1 => (100_u16..600).prop_map(Act::Keys),
        3 => Just(Act::Resize),
        4 => (0_u16..80).prop_map(Act::Move),
        8 => Just(Act::Change),
        2 => (10_u16..500).prop_map(Act::Changes),
        2 => prop_oneof![Just(1_u16), 15_u16..40].prop_map(Act::BackgroundPanics),
        1 => Just(Act::Quit),
        1 => Just(Act::PanicKey),
        1 => Just(Act::TickPanic),
        1 => Just(Act::DrawPanic),
        1 => Just(Act::Stop),
        1 => Just(Act::Gone),
    ]
}

fn script() -> impl Strategy<Value = Vec<(u16, Act)>> {
    prop::collection::vec(
        (
            prop_oneof![3 => Just(0_u16), 3 => 0_u16..20, 1 => 0_u16..2_000],
            act(),
        ),
        0..120,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_loop_keeps_its_rules(
        script in script(),
        second in 0_u64..60,
        cost in 0_u64..=5,
        save_panics in prop::bool::weighted(0.05),
    ) {
        let ran = simulate(&script, second, Duration::from_millis(cost), save_panics);
        check(&ran)?;
    }
}

#[test]
fn a_wake_storm_draws_once_a_frame_and_a_key_is_answered_at_once() {
    let mut script = vec![(0, Act::Keys(1))];
    for _ in 0..200 {
        script.push((1, Act::Change));
    }
    script.push((0, Act::Keys(1)));
    let ran = simulate(&script, 0, Duration::ZERO, false);
    assert!(check(&ran).is_ok(), "{:?}", check(&ran));
    let draws = ran
        .world
        .entries
        .iter()
        .filter(|entry| matches!(entry, Entry::Draw(_)))
        .count();
    // 200 ms of wakes, a draw a frame: about 13, never one a wake.
    assert!((10..=20).contains(&draws), "{draws} draws");
}

#[test]
fn a_wake_with_no_stale_pane_is_drawn() {
    let ran = simulate(&[(500, Act::Change)], 0, Duration::ZERO, false);
    assert!(check(&ran).is_ok(), "{:?}", check(&ran));
    let draws: Vec<Duration> = ran
        .world
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Draw(at) => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(draws.len(), 2, "the first, then the wake's: {draws:?}");
    assert_eq!(draws[1], Duration::from_millis(500), "at once");
}

#[test]
fn a_panic_in_save_still_puts_the_terminal_and_the_hook_back() {
    let ran = simulate(&[(10, Act::Quit)], 0, Duration::ZERO, true);
    assert!(ran.panicked);
    assert!(!ran.sim.set_up && !ran.sim.hooked);
}

/// Setting the panic hook while a panic unwinds panics again, and the
/// process aborts: the terminal is put back with every panic caught.
#[test]
fn the_terminal_is_never_put_back_while_a_panic_unwinds() {
    for (script, save_panics) in [
        (vec![(10, Act::Quit)], true),
        (vec![(10, Act::PanicKey)], false),
        (vec![(10, Act::PanicKey)], true),
        (vec![(10, Act::DrawPanic)], true),
    ] {
        let ran = simulate(&script, 0, Duration::ZERO, save_panics);
        assert!(ran.panicked, "{script:?}");
        assert_eq!(ran.sim.restored_unwinding, 0, "{script:?} {save_panics}");
        assert_eq!(ran.world.saved, 1, "{script:?}");
    }
}

#[test]
fn a_flood_of_keys_waits_in_the_terminal_and_none_is_lost() {
    let ran = simulate(&[(0, Act::Keys(2_000))], 0, Duration::from_millis(1), false);
    assert!(check(&ran).is_ok(), "{:?}", check(&ran));
    let handed = ran
        .world
        .entries
        .iter()
        .filter(|entry| matches!(entry, Entry::Handed(..)))
        .count();
    assert_eq!(handed, 2_000);
}

#[test]
fn resizes_and_mouse_moves_coalesce() {
    let queue = Queue::default();
    for column in 0..1_000 {
        let _ = queue.offer(event::Event::Resize(column, 24));
        let mouse = MouseEvent {
            kind: MouseEventKind::Moved,
            column,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        let _ = queue.offer(event::Event::Mouse(mouse));
    }
    assert_eq!(queue.len(), 2, "one move and one resize");
    assert!(
        matches!(queue.pop(), Some(event::Event::Mouse(mouse)) if mouse.column == 999),
        "the last move"
    );
}

#[test]
fn a_full_queue_refuses_more_keys_and_never_drops_one() {
    let queue = Queue::default();
    for id in 0..u32::try_from(Queue::MOST).unwrap_or(0) {
        assert_eq!(queue.offer(key_of(id)), Offered::Taken);
    }
    assert_eq!(queue.offer(key_of(9_999)), Offered::Full);
    assert_eq!(queue.len(), Queue::MOST);
    queue.close();
    assert_eq!(queue.offer(key_of(9_999)), Offered::Closed);
    assert!(
        !queue.push(&key_of(9_999)),
        "a closed queue lets the reader go"
    );
}

/// Threads that change something then wake, against a loop that waits
/// and takes the wake: once they are done, the loop has seen the last
/// change. A lost wake leaves it asleep with a change not drawn.
#[test]
fn no_wake_is_lost_between_the_loop_s_look_and_its_sleep() {
    for _ in 0..20 {
        let queue = Arc::new(Queue::default());
        let version = Arc::new(AtomicU64::new(0));
        let done = Arc::new(AtomicBool::new(false));
        let waker = Waker::default();
        {
            let queue = Arc::clone(&queue);
            waker.set(move || queue.wake());
        }
        let workers: Vec<_> = (0..4)
            .map(|_| {
                let (waker, version) = (waker.clone(), Arc::clone(&version));
                std::thread::spawn(move || {
                    for _ in 0..2_000 {
                        version.fetch_add(1, Ordering::SeqCst);
                        waker.wake();
                    }
                })
            })
            .collect();
        let looper = {
            let (queue, version, done) =
                (Arc::clone(&queue), Arc::clone(&version), Arc::clone(&done));
            std::thread::spawn(move || {
                let mut seen = 0;
                loop {
                    if done.load(Ordering::SeqCst) && seen == version.load(Ordering::SeqCst) {
                        return true;
                    }
                    let began = Instant::now();
                    queue.wait(Duration::from_secs(5), true);
                    if began.elapsed() >= Duration::from_secs(5) {
                        return false;
                    }
                    if queue.flags().woken {
                        // What it draws: the state as it is now.
                        seen = version.load(Ordering::SeqCst);
                    }
                }
            })
        };
        for worker in workers {
            let _ = worker.join();
        }
        done.store(true, Ordering::SeqCst);
        // Done counts as a change too: one last wake says so.
        waker.wake();
        assert!(looper.join().unwrap_or(false), "a wake was lost");
    }
}

/// A reader filling the queue faster than the loop takes it: it waits
/// for room, every key arrives in order, and closing lets it go.
#[test]
fn a_reader_waits_for_room_and_every_key_arrives_in_order() {
    let queue = Arc::new(Queue::default());
    let reader = {
        let queue = Arc::clone(&queue);
        std::thread::spawn(move || {
            for id in 0..5_000 {
                if !queue.push(&key_of(id)) {
                    return id;
                }
            }
            5_000
        })
    };
    let mut next = 0;
    while next < 5_000 {
        queue.wait(Duration::from_millis(100), true);
        assert!(queue.len() <= Queue::MOST);
        while let Some(event::Event::Key(key)) = queue.pop() {
            let KeyCode::Char(c) = key.code else {
                panic!("not a key");
            };
            assert_eq!(id_of(c), Some(next));
            next += 1;
        }
    }
    assert_eq!(reader.join().unwrap_or(0), 5_000);
    // A reader blocked on a full queue is let go by its close.
    let blocked = {
        let queue = Arc::new(Queue::default());
        for id in 0..u32::try_from(Queue::MOST).unwrap_or(0) {
            let _ = queue.offer(key_of(id));
        }
        let pushing = {
            let queue = Arc::clone(&queue);
            std::thread::spawn(move || queue.push(&key_of(0)))
        };
        std::thread::sleep(Duration::from_millis(20));
        queue.close();
        pushing.join().unwrap_or(true)
    };
    assert!(!blocked, "the reader let go");
}

#[test]
fn a_paste_is_held_to_a_size_at_a_character_s_start() {
    let queue = Queue::default();
    // Three bytes a character, so the cap falls inside one.
    let huge = "€".repeat(Queue::MOST_PASTE);
    assert_eq!(queue.offer(event::Event::Paste(huge)), Offered::Taken);
    let Some(event::Event::Paste(kept)) = queue.pop() else {
        panic!("the paste");
    };
    assert!(kept.len() <= Queue::MOST_PASTE, "{} bytes", kept.len());
    assert!(kept.len() > Queue::MOST_PASTE - 3);
    assert!(kept.chars().all(|c| c == '€'));
    let small = "hello".to_owned();
    assert_eq!(
        queue.offer(event::Event::Paste(small.clone())),
        Offered::Taken
    );
    assert_eq!(queue.pop(), Some(event::Event::Paste(small)));
}
