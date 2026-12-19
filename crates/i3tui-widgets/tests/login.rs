//! A login's lockouts after a right password.

use std::time::{Duration, Instant};

use i3tui_tiles::Theme;
use i3tui_widgets::auth::{Attempt, Login, Logout, LogoutView, Policy};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

fn wrong(login: &mut Login, now: Instant) -> Attempt {
    login.type_str("nope");
    login.submit(now, |_, secret| secret == "right")
}

#[test]
fn a_login_let_in_starts_its_lockouts_over() {
    let policy = Policy {
        tries: 2,
        wait: Duration::from_secs(30),
        most: Duration::from_secs(600),
    };
    let mut login = Login::new("Sign in").with_policy(policy);
    login.type_str("ada");
    login.next();
    let mut now = Instant::now();
    wrong(&mut login, now);
    assert!(matches!(wrong(&mut login, now), Attempt::LockedOut { .. }));
    now += Duration::from_secs(31);
    login.type_str("right");
    assert_eq!(
        login.submit(now, |_, secret| secret == "right"),
        Attempt::Granted("ada".to_owned())
    );
    assert_eq!(login.lockouts(), 0);
    assert_eq!(login.next_wait(), Duration::from_secs(30));

    wrong(&mut login, now);
    assert!(matches!(wrong(&mut login, now), Attempt::LockedOut { .. }));
    assert_eq!(login.locked(now), Some(Duration::from_secs(30)));
}

#[test]
fn a_logout_with_more_lines_than_a_screen_holds_draws_in_the_box() {
    let logout = Logout::new("x").with_message(&"a\n".repeat(65532));
    let theme = Theme::default();
    let area = Rect::new(0, 0, 40, 10);
    let mut buf = Buffer::empty(area);
    LogoutView::new(&logout, &theme, Instant::now()).render(area, &mut buf);
    let top: String = (0..40).map(|x| buf[(x, 0)].symbol()).collect();
    assert!(top.contains("Log out"), "{top:?}");
}
