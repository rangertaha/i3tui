//! The model of a login and a logout, apart from how they're drawn: the
//! fields typed, the passphrase kept hidden and wiped, wrong tries that
//! lock out for longer each time, a logout's countdown, and with the
//! `passphrase` feature a passphrase kept as an Argon2 hash. The widgets'
//! login screens use it, and so will the components'.
//!
//! [`Login`] is a username and a password typed hidden. [`Login::submit`]
//! hands the two to a check you give and answers with an [`Attempt`].
//! After [`Policy::tries`] wrong ones in a row it locks out for
//! [`Policy::wait`], twice as long each lockout after (up to
//! [`Policy::most`], and back to the first once let in).
//!
//! [`Logout`] is a confirm to log out, Log out or Stay, and, if given a
//! time, a countdown that logs out when it runs out.
//!
//! ```
//! use std::time::{Duration, Instant};
//! use i3tui_text::auth::{Attempt, Login, Policy};
//!
//! let now = Instant::now();
//! let check = |user: &str, secret: &str| user == "ada" && secret == "open sesame";
//! let mut login = Login::new("Sign in").with_policy(Policy {
//!     tries: 2,
//!     wait: Duration::from_secs(30),
//!     most: Duration::from_secs(600),
//! });
//! login.type_str("ada");
//! login.next();
//! login.type_str("wrong");
//! assert_eq!(login.submit(now, check), Attempt::Denied { left: 1 });
//! login.type_str("wrong again");
//! assert!(matches!(login.submit(now, check), Attempt::LockedOut { .. }));
//! assert_eq!(login.locked(now), Some(Duration::from_secs(30)));
//! // Locked: the right password waits too.
//! login.type_str("open sesame");
//! assert!(matches!(login.submit(now, check), Attempt::Waiting { .. }));
//! let later = now + Duration::from_secs(31);
//! login.type_str("open sesame");
//! assert_eq!(login.submit(later, check), Attempt::Granted("ada".to_owned()));
//! ```

use std::time::{Duration, Instant};

/// The longest a wait is taken as (a hundred years): a host's policy of
/// `Duration::MAX` waits that long, never past what time can say.
const LONGEST: Duration = Duration::from_hours(100 * 365 * 24);

/// How many wrong tries lock a login out, and for how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// Wrong tries in a row before a lockout.
    pub tries: u32,
    /// The first lockout's length; each after it is twice the one before.
    pub wait: Duration,
    /// The longest a lockout grows.
    pub most: Duration,
}

impl Default for Policy {
    /// Three tries, then 30 seconds, doubling up to 15 minutes.
    fn default() -> Self {
        Self {
            tries: 3,
            wait: Duration::from_secs(30),
            most: Duration::from_mins(15),
        }
    }
}

/// What a login's submit came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attempt {
    /// Let in: the user's name (empty for a passphrase alone).
    Granted(String),
    /// Wrong: the tries left before a lockout.
    Denied {
        /// Tries left.
        left: u32,
    },
    /// Wrong, and the last try: locked out until then.
    LockedOut {
        /// When it may be tried again.
        until: Instant,
    },
    /// Locked out already: not tried.
    Waiting {
        /// The time left.
        left: Duration,
    },
    /// A field left empty: not tried.
    Empty,
}

/// The fields of a login, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The user's name.
    User,
    /// The password.
    Secret,
}

/// A login. Its passphrase is never printed ([`Debug`] hides it) and
/// is overwritten when cleared, deleted or dropped.
#[derive(Clone)]
pub struct Login {
    title: String,
    user: Vec<char>,
    secret: Vec<char>,
    focus: Focus,
    failures: u32,
    lockouts: u32,
    until: Option<Instant>,
    message: Option<(bool, String)>,
    policy: Policy,
}

impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Login")
            .field("title", &self.title)
            .field("user", &self.user())
            .field("secret", &format_args!("<{} hidden>", self.secret.len()))
            .field("focus", &self.focus)
            .field("failures", &self.failures)
            .field("lockouts", &self.lockouts)
            .field("until", &self.until)
            .field("message", &self.message)
            .field("policy", &self.policy)
            .finish()
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        self.forget_secret();
    }
}

/// Overwrites `bytes` with zeroes, kept from being optimised away.
fn wipe(mut bytes: Vec<u8>) {
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

/// Pushes `c` onto `secret`. A Vec that grows moves to a new buffer and
/// frees the old one as it is, so here it moves by hand and the old one
/// is overwritten first.
fn push_secret(secret: &mut Vec<char>, c: char) {
    if secret.len() == secret.capacity() {
        drop(grow(secret));
    }
    secret.push(c);
}

/// Moves `secret` to a buffer twice the size, and gives back the old one
/// overwritten.
fn grow(secret: &mut Vec<char>) -> Vec<char> {
    let mut grown = Vec::with_capacity((secret.capacity() * 2).max(64));
    grown.extend_from_slice(secret);
    let mut old = std::mem::replace(secret, grown);
    old.fill('\0');
    std::hint::black_box(&old);
    old
}

/// `secret` as a string, in a buffer sized up front so it never grows.
fn secret_string(secret: &[char]) -> String {
    let mut text = String::with_capacity(secret.iter().map(|c| c.len_utf8()).sum());
    text.extend(secret);
    text
}

impl Login {
    /// A login titled `title`, asking a user's name and a passphrase.
    #[must_use]
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            user: Vec::new(),
            secret: Vec::new(),
            focus: Focus::User,
            failures: 0,
            lockouts: 0,
            until: None,
            message: None,
            policy: Policy::default(),
        }
    }

    /// The user's name filled in: the focus on the passphrase.
    #[must_use]
    pub fn with_user(mut self, user: &str) -> Self {
        self.user = user.chars().collect();
        self.focus = Focus::Secret;
        self
    }

    /// With `policy`'s tries and lockouts.
    #[must_use]
    pub fn with_policy(mut self, policy: Policy) -> Self {
        self.policy = policy;
        self
    }

    /// Its title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The user's name typed.
    #[must_use]
    pub fn user(&self) -> String {
        self.user.iter().collect()
    }

    /// The field with the focus.
    #[must_use]
    pub const fn focus(&self) -> Focus {
        self.focus
    }

    /// The wrong tries since the last lockout or the last let in.
    #[must_use]
    pub const fn failures(&self) -> u32 {
        self.failures
    }

    /// The lockouts since the last let in.
    #[must_use]
    pub const fn lockouts(&self) -> u32 {
        self.lockouts
    }

    /// What it says under its fields: whether an error, and the words.
    #[must_use]
    pub fn message(&self) -> Option<(bool, &str)> {
        self.message
            .as_ref()
            .map(|(error, text)| (*error, text.as_str()))
    }

    /// The time left locked out at `now`, if locked out.
    #[must_use]
    pub fn locked(&self, now: Instant) -> Option<Duration> {
        self.until
            .and_then(|until| until.checked_duration_since(now))
            .filter(|left| !left.is_zero())
    }

    /// How many characters of passphrase are typed, to draw that many
    /// dots.
    #[must_use]
    pub fn secret_len(&self) -> usize {
        self.secret.len()
    }

    /// Its tries and lockouts.
    #[must_use]
    pub const fn policy(&self) -> Policy {
        self.policy
    }

    /// How long the lockout it's in, or was last in, lasts in all: for a
    /// bar of the time left. None before its first lockout.
    #[must_use]
    pub fn lockout_length(&self) -> Option<Duration> {
        self.until?;
        let wait = self
            .policy
            .wait
            .saturating_mul(2u32.saturating_pow(self.lockouts.saturating_sub(1).min(31)));
        Some(wait.min(self.policy.most))
    }

    /// How long the next lockout lasts.
    #[must_use]
    pub fn next_wait(&self) -> Duration {
        let doubled = self
            .policy
            .wait
            .saturating_mul(2u32.saturating_pow(self.lockouts.min(31)));
        doubled.min(self.policy.most)
    }

    /// Types `c` into the field with the focus.
    pub fn type_char(&mut self, c: char) {
        match self.focus {
            Focus::User => self.user.push(c),
            Focus::Secret => push_secret(&mut self.secret, c),
        }
    }

    /// Types `text` into the field with the focus.
    pub fn type_str(&mut self, text: &str) {
        text.chars().for_each(|c| self.type_char(c));
    }

    /// Deletes the last character of the field with the focus.
    pub fn backspace(&mut self) {
        match self.focus {
            Focus::User => {
                self.user.pop();
            }
            Focus::Secret => {
                if let Some(last) = self.secret.last_mut() {
                    *last = '\0';
                }
                self.secret.pop();
            }
        }
    }

    /// Tab: the other field.
    pub const fn next(&mut self) {
        self.focus = match self.focus {
            Focus::User => Focus::Secret,
            Focus::Secret => Focus::User,
        };
    }

    /// Clears the passphrase typed, its characters overwritten.
    fn forget_secret(&mut self) {
        self.secret.iter_mut().for_each(|c| *c = '\0');
        std::hint::black_box(&self.secret);
        self.secret.clear();
    }

    /// Submits it at `now`: `check` is handed the user's name and the
    /// passphrase, unless locked out or a field is empty. The passphrase
    /// is cleared after, right or wrong.
    pub fn submit(&mut self, now: Instant, check: impl FnOnce(&str, &str) -> bool) -> Attempt {
        if let Some(left) = self.locked(now) {
            self.forget_secret();
            return Attempt::Waiting { left };
        }
        self.until = None;
        let user = self.user();
        if user.trim().is_empty() || self.secret.is_empty() {
            self.message = Some((true, "both fields are needed".to_owned()));
            self.focus = if user.trim().is_empty() {
                Focus::User
            } else {
                Focus::Secret
            };
            return Attempt::Empty;
        }
        let secret = secret_string(&self.secret);
        let right = check(&user, &secret);
        wipe(secret.into_bytes());
        self.forget_secret();
        if right {
            // Let in, it starts over: the next lockout is the first.
            self.failures = 0;
            self.lockouts = 0;
            self.message = None;
            return Attempt::Granted(user);
        }
        self.failures += 1;
        self.focus = Focus::Secret;
        let left = self.policy.tries.saturating_sub(self.failures);
        if left == 0 {
            let until = now + self.next_wait().min(LONGEST);
            self.until = Some(until);
            self.lockouts += 1;
            self.failures = 0;
            self.message = None;
            return Attempt::LockedOut { until };
        }
        self.message = Some((
            true,
            format!(
                "wrong username or password · {left} {} left",
                if left == 1 { "try" } else { "tries" }
            ),
        ));
        Attempt::Denied { left }
    }
}

/// `left` as minutes and seconds, rounded up: `0:30`, `2:00`.
#[must_use]
pub fn countdown(left: Duration) -> String {
    let secs = left.as_secs() + u64::from(left.subsec_nanos() > 0);
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// What a logout was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoutAnswer {
    /// Log out (chosen, or its countdown ran out).
    LogOut,
    /// Stay logged in.
    Stay,
}

/// A confirm to log out, with a countdown if given a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logout {
    user: String,
    message: String,
    button: usize,
    deadline: Option<(Instant, Duration)>,
}

impl Logout {
    /// Logging `user` out (empty: no name said).
    #[must_use]
    pub fn new(user: &str) -> Self {
        Self {
            user: user.to_owned(),
            message: String::new(),
            button: 0,
            deadline: None,
        }
    }

    /// Saying `message` under the question.
    #[must_use]
    pub fn with_message(mut self, message: &str) -> Self {
        message.clone_into(&mut self.message);
        self
    }

    /// Logging out by itself `after` from `now`, unless Stay is chosen.
    #[must_use]
    pub fn after(mut self, after: Duration, now: Instant) -> Self {
        self.deadline = Some((now + after.min(LONGEST), after));
        self
    }

    /// The user it logs out, empty when no name is said.
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }

    /// What it says under the question.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Whether it counts down to logging out by itself.
    #[must_use]
    pub const fn counts_down(&self) -> bool {
        self.deadline.is_some()
    }

    /// Stops its countdown: once answered, it's not due again.
    pub const fn stop_countdown(&mut self) {
        self.deadline = None;
    }

    /// The button chosen: 0 Log out, 1 Stay.
    #[must_use]
    pub const fn button(&self) -> usize {
        self.button
    }

    /// Tab: the other button.
    pub const fn next_button(&mut self) {
        self.button = 1 - self.button;
    }

    /// Button `button` chosen, 0 Log out or 1 Stay, and answered: a
    /// click on it.
    pub fn choose(&mut self, button: usize) -> LogoutAnswer {
        self.button = button.min(1);
        self.enter()
    }

    /// Enter: the button chosen.
    #[must_use]
    pub const fn enter(&self) -> LogoutAnswer {
        if self.button == 0 {
            LogoutAnswer::LogOut
        } else {
            LogoutAnswer::Stay
        }
    }

    /// Esc: stay.
    #[must_use]
    pub const fn escape(&self) -> LogoutAnswer {
        LogoutAnswer::Stay
    }

    /// The countdown's time left at `now`, if it has one.
    #[must_use]
    pub fn left(&self, now: Instant) -> Option<Duration> {
        self.deadline
            .map(|(at, _)| at.checked_duration_since(now).unwrap_or_default())
    }

    /// Whether its countdown has run out at `now`.
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        self.left(now).is_some_and(|left| left.is_zero())
    }
}

/// A passphrase kept as an Argon2 hash: a PHC string to store (it holds
/// its salt and parameters), checked against what is typed.
#[cfg(feature = "passphrase")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passphrase(String);

#[cfg(feature = "passphrase")]
impl Passphrase {
    /// `secret` hashed, with a new random salt.
    ///
    /// # Errors
    ///
    /// When it cannot be hashed (no randomness to be had, say).
    pub fn new(secret: &str) -> Result<Self, String> {
        use argon2::password_hash::PasswordHasher;
        argon2::Argon2::default()
            .hash_password(secret.as_bytes())
            .map(|hash| Self(hash.to_string()))
            .map_err(|error| error.to_string())
    }

    /// A hash stored before, as its PHC string.
    ///
    /// # Errors
    ///
    /// When `phc` is not a PHC string.
    pub fn from_phc(phc: &str) -> Result<Self, String> {
        argon2::password_hash::phc::PasswordHash::new(phc)
            .map(|_| Self(phc.to_owned()))
            .map_err(|error| error.to_string())
    }

    /// Its PHC string, to store.
    #[must_use]
    pub fn phc(&self) -> &str {
        &self.0
    }

    /// Whether `secret` is it (compared in constant time).
    #[must_use]
    pub fn verify(&self, secret: &str) -> bool {
        use argon2::password_hash::PasswordVerifier;
        argon2::password_hash::phc::PasswordHash::new(&self.0).is_ok_and(|hash| {
            argon2::Argon2::default()
                .verify_password(secret.as_bytes(), &hash)
                .is_ok()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn right(user: &str, secret: &str) -> bool {
        user == "ada" && secret == "pass"
    }

    #[test]
    fn debug_hides_the_password() {
        let mut login = Login::new("Login").with_user("ada");
        login.type_str("hunter2");
        let printed = format!("{login:?}");
        assert!(!printed.contains("hunter2"), "{printed}");
        assert!(!printed.contains("'h'"), "{printed}");
        assert!(printed.contains("<7 hidden>"), "{printed}");
    }

    #[test]
    fn a_passphrase_that_outgrows_its_buffer_leaves_none_of_it_behind() {
        let typed = "pässwörd ".repeat(40);
        let mut login = Login::new("Sign in").with_user("ada");
        login.type_str(&typed);
        assert_eq!(login.secret.iter().collect::<String>(), typed);
        let mut secret = login.secret.clone();
        let old = grow(&mut secret);
        assert_eq!(old.len(), login.secret.len());
        assert!(old.iter().all(|c| *c == '\0'), "the old buffer is wiped");
        // The string made from it is sized up front, so it never moves
        // and leaves a copy.
        let text = secret_string(&secret);
        assert_eq!(
            (text.as_str(), text.capacity()),
            (typed.as_str(), typed.len())
        );
    }

    #[test]
    fn tab_and_enter_go_from_the_username_to_the_password() {
        let mut login = Login::new("Login");
        assert_eq!(login.focus(), Focus::User);
        login.next();
        assert_eq!(login.focus(), Focus::Secret);
        login.next();
        assert_eq!(login.focus(), Focus::User);
    }

    #[test]
    fn an_empty_field_is_not_tried_and_the_passphrase_is_cleared_after_a_try() {
        let now = Instant::now();
        let mut login = Login::new("Sign in");
        login.type_str("ada");
        assert_eq!(
            login.submit(now, |_, _| panic!("not tried")),
            Attempt::Empty
        );
        assert_eq!(login.focus(), Focus::Secret);
        login.type_str("nope");
        assert_eq!(login.submit(now, right), Attempt::Denied { left: 2 });
        assert!(login.secret.is_empty(), "cleared");
        assert_eq!(
            login.message(),
            Some((true, "wrong username or password · 2 tries left"))
        );
        login.type_str("pass");
        assert_eq!(login.submit(now, right), Attempt::Granted("ada".to_owned()));
        assert_eq!(login.failures(), 0);
    }

    #[test]
    fn a_policy_of_waits_past_what_time_says_never_panics() {
        let policy = Policy {
            tries: 1,
            wait: Duration::MAX,
            most: Duration::MAX,
        };
        let now = Instant::now();
        let mut login = Login::new("Sign in").with_user("ada").with_policy(policy);
        login.type_str("nope");
        assert!(matches!(
            login.submit(now, right),
            Attempt::LockedOut { .. }
        ));
        let _ = Logout::new("ada").after(Duration::MAX, now);
    }

    #[test]
    fn each_lockout_lasts_twice_the_one_before_up_to_the_most() {
        let policy = Policy {
            tries: 1,
            wait: Duration::from_secs(30),
            most: Duration::from_secs(100),
        };
        let mut now = Instant::now();
        let mut login = Login::new("Sign in").with_user("ada").with_policy(policy);
        for wait in [30, 60, 100, 100] {
            login.type_str("nope");
            assert_eq!(
                login.submit(now, right),
                Attempt::LockedOut {
                    until: now + Duration::from_secs(wait)
                }
            );
            now += Duration::from_secs(wait);
            assert_eq!(login.locked(now), None, "over after {wait} s");
        }
        assert_eq!(login.lockouts(), 4);
    }

    #[test]
    fn countdowns_round_up() {
        assert_eq!(countdown(Duration::from_millis(29_100)), "0:30");
        assert_eq!(countdown(Duration::from_secs(120)), "2:00");
        assert_eq!(countdown(Duration::ZERO), "0:00");
    }

    #[test]
    fn a_logout_counts_down_is_due_at_zero_and_a_click_chooses() {
        let now = Instant::now();
        let mut logout = Logout::new("ada").after(Duration::from_secs(10), now);
        assert!(!logout.due(now));
        assert!(logout.due(now + Duration::from_secs(10)));
        assert_eq!(logout.left(now), Some(Duration::from_secs(10)));
        assert_eq!(logout.choose(1), LogoutAnswer::Stay);
        assert_eq!(logout.button(), 1);
        assert_eq!(logout.choose(7), LogoutAnswer::Stay, "past the last: Stay");
        assert_eq!(logout.choose(0), LogoutAnswer::LogOut);
    }

    #[cfg(feature = "passphrase")]
    #[test]
    fn a_passphrase_is_kept_hashed_and_checked() {
        let kept = Passphrase::new("open sesame").unwrap_or_else(|error| panic!("{error}"));
        assert!(kept.phc().starts_with("$argon2"), "{}", kept.phc());
        assert!(!kept.phc().contains("open sesame"));
        let read = Passphrase::from_phc(kept.phc()).unwrap_or_else(|error| panic!("{error}"));
        assert!(read.verify("open sesame"));
        assert!(!read.verify("open sesame "));
        assert!(Passphrase::from_phc("not a hash").is_err());
    }

    /// A hash stored before (another Argon2 library's, other parameters)
    /// still reads and checks: its parameters are taken from it.
    #[cfg(feature = "passphrase")]
    #[test]
    fn a_passphrase_kept_before_still_checks() {
        let phc = "$argon2id$v=19$m=65536,t=3,p=4$PtXNCE9jMfEGmO5OaN4/lA$y1iSR9s/QjUe0XVLXIF2oMvws6glPDuFVr5TGbCHD04";
        let read = Passphrase::from_phc(phc).unwrap_or_else(|error| panic!("{error}"));
        assert!(read.verify("hunter42"));
        assert!(!read.verify("hunter43"));
    }
}
