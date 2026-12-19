//! Stores: a provider that owns its value, and the setters that change it.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::Cell;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Cx, Element, Handled, KeyCode, Provider, Providers, Setter, Stack, StoreProvider, Text,
    component,
};

#[derive(Clone, Debug, Default, PartialEq)]
struct Session {
    user: String,
    unread: u32,
}

thread_local! {
    static SETTER: Cell<Option<Setter<Session>>> = const { Cell::new(None) };
}

fn setter() -> Setter<Session> {
    SETTER
        .with(Cell::get)
        .unwrap_or_else(|| panic!("nothing took the setter"))
}

fn whole(cx: &mut Cx, _: &()) -> Element {
    let (session, set) = cx.use_store::<Session>();
    SETTER.with(|s| s.set(Some(set)));
    Text::new(format!("{} {}", session.user, session.unread)).into()
}

fn user_only(cx: &mut Cx, _: &()) -> Element {
    let user = cx.use_context_select(|s: &Session| s.user.clone());
    Text::new(user).into()
}

fn sets_only(cx: &mut Cx, _: &()) -> Element {
    let set = cx.use_setter::<Session>();
    Element::from(Text::new("+"))
        .focusable(true)
        .on_key(move |key| {
            if key.code != KeyCode::Char('n') {
                return Handled::No;
            }
            // Three changes in one handler, one render for the readers.
            set.update(|s| s.unread += 1);
            set.update(|s| s.unread += 1);
            set.update(|s| s.user = "ann".into());
            Handled::Yes
        })
}

fn session() -> Session {
    Session {
        user: "bob".into(),
        unread: 0,
    }
}

fn app() -> Element {
    StoreProvider::new(session())
        .child(
            Stack::new()
                .child(component(whole, ()))
                .child(component(user_only, ()))
                .child(component(sets_only, ())),
        )
        .into()
}

const WHOLE: &str = "root/Stack/whole";
const USER: &str = "root/Stack/user_only";
const SETS: &str = "root/Stack/sets_only";

#[test]
fn a_setter_in_a_handler_changes_the_store_and_readers_render_once() {
    let mut t = TestApp::new(app()).size(10, 1);
    let (whole, sets) = (t.renders(WHOLE), t.renders(SETS));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('n'));
    assert_eq!(setter().get().map(|s| s.unread), Some(2));
    t.frame();
    assert_eq!(t.renders(WHOLE), whole + 1, "three changes, one render");
    assert_eq!(
        t.renders(SETS),
        sets,
        "a setter alone doesn't read the value"
    );
    assert_eq!(setter().get().map(|s| s.user), Some("ann".into()));
}

#[test]
fn changes_batch_into_the_next_frame() {
    fn whole_store(_cx: &mut Cx, _: &()) -> Element {
        StoreProvider::new(session())
            .child(component(whole, ()))
            .into()
    }
    let mut t = TestApp::new(component(whole_store, ())).size(10, 1);
    assert_eq!(t.screen(), "bob 0");
    let before = t.renders("root/whole_store/whole");
    let set = setter();
    for _ in 0..5 {
        set.update(|s| s.unread += 1);
    }
    assert_eq!(t.screen(), "bob 0", "nothing draws until the next frame");
    t.frame();
    assert_eq!(t.screen(), "bob 5");
    assert_eq!(t.renders("root/whole_store/whole"), before + 1);
}

#[test]
fn a_select_reader_renders_only_when_its_part_changes() {
    let mut t = TestApp::new(app()).size(10, 1);
    let user = t.renders(USER);
    setter().update(|s| s.unread = 7);
    t.frame();
    assert_eq!(t.renders(USER), user, "unread isn't its part");
    setter().update(|s| s.user = "cy".into());
    t.frame();
    assert_eq!(t.renders(USER), user + 1, "user is");
}

#[test]
fn an_equal_value_renders_nothing() {
    let mut t = TestApp::new(app()).size(10, 1);
    let whole = t.renders(WHOLE);
    setter().set(session());
    t.frame();
    assert_eq!(t.renders(WHOLE), whole);
}

fn plain(_cx: &mut Cx, _: &()) -> Element {
    Text::new("x").into()
}

#[test]
fn stacked_stores_leave_paths_as_they_were() {
    let bare = TestApp::new(component(plain, ())).size(4, 1);
    assert!(bare.mounted("root/plain"));
    let stacked = TestApp::new(
        Providers::new()
            .with(session())
            .with(3u32)
            .with("on")
            .child(component(plain, ())),
    )
    .size(4, 1);
    assert!(stacked.mounted("root/plain"));
    assert_eq!(stacked.screen(), "x");
}

#[test]
fn stacked_stores_each_give_their_value_the_first_outermost() {
    fn reads(cx: &mut Cx, _: &()) -> Element {
        let (n, _) = cx.use_store::<u32>();
        let (s, _) = cx.use_store::<Session>();
        Text::new(format!("{n} {}", s.user)).into()
    }
    let t = TestApp::new(
        Providers::new()
            .with(1u32)
            .with(session())
            .with(2u32)
            .child(component(reads, ())),
    )
    .size(10, 1);
    assert_eq!(t.screen(), "2 bob", "the nearest u32 wins");
}

#[test]
fn a_store_with_none_above_shows_an_error() {
    let t = TestApp::new(component(whole, ())).size(50, 1);
    assert_eq!(t.screen(), "ERROR no store of Session is above root/whole");
}

#[test]
fn try_use_store_with_none_above_gives_none() {
    fn maybe(cx: &mut Cx, _: &()) -> Element {
        let found = cx.try_use_store::<Session>().is_some();
        Text::new(format!("{found}")).into()
    }
    let t = TestApp::new(component(maybe, ())).size(10, 1);
    assert_eq!(t.screen(), "false");
    // A plain provider of the type nearer than any store isn't a store.
    let t = TestApp::new(
        StoreProvider::new(session())
            .child(Provider::new(session()).child(component(maybe, ())))
            .into(),
    )
    .size(10, 1);
    assert_eq!(t.screen(), "false");
}

#[test]
fn a_new_value_from_above_replaces_what_was_set() {
    thread_local! {
        static GIVEN: Cell<Option<i3tui_kernel::State<u32>>> = const { Cell::new(None) };
    }
    fn reads(cx: &mut Cx, _: &()) -> Element {
        let (n, set) = cx.use_store::<u32>();
        N.with(|c| c.set(Some(set)));
        Text::new(format!("{n}")).into()
    }
    thread_local! {
        static N: Cell<Option<Setter<u32>>> = const { Cell::new(None) };
    }
    fn host(cx: &mut Cx, _: &()) -> Element {
        let given = cx.use_state(|| 1u32);
        GIVEN.with(|g| g.set(Some(given)));
        StoreProvider::new(given.get())
            .child(component(reads, ()))
            .into()
    }
    let mut t = TestApp::new(component(host, ())).size(4, 1);
    assert_eq!(t.screen(), "1");
    let set = N.with(Cell::get).unwrap_or_else(|| unreachable!());
    set.set(5);
    t.frame();
    assert_eq!(
        t.screen(),
        "5",
        "what was set stays while the given is the same"
    );
    let given = GIVEN.with(Cell::get).unwrap_or_else(|| unreachable!());
    given.set(9);
    t.frame();
    assert_eq!(t.screen(), "9");
}

#[test]
fn a_change_made_inside_an_update_that_changes_nothing_is_kept() {
    let mut t = TestApp::new(app()).size(10, 1);
    let set = setter();
    // The outer update calls something that changes the same store.
    set.update(|_| set.update(|s| s.unread = 4));
    assert_eq!(set.get().map(|s| s.unread), Some(4));
    set.update(|_| set.set(session()));
    assert_eq!(set.get(), Some(session()));
    t.frame();
    assert!(t.screen().ends_with("ob 0"), "{}", t.screen());
}

#[test]
#[should_panic(expected = "changed inside its own update")]
fn two_changes_that_would_lose_one_panic_rather_than_drop_it() {
    let _t = TestApp::new(app()).size(10, 1);
    let set = setter();
    set.update(|s| {
        s.user = "ann".into();
        set.update(|s| s.unread = 4);
    });
}
