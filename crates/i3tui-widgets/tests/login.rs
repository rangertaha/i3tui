//! A login's lockouts after a right password.

use std::time::{Duration, Instant};

use i3tui_widgets::auth::{Attempt, Login, Policy};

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
