//! Login, lockout and logout screens. Their model, the tries, the
//! lockouts and the passphrase's Argon2 hash, is `i3tui_text::auth`.
//!
//! [`Login`] is the model of a login: a username and a password typed
//! hidden, nothing more; Enter in the username goes to the password,
//! Enter in the password logs in. It keeps the wrong tries so far. [`Login::submit`] hands the two to
//! a check the application gives and answers with an [`Attempt`]. After
//! [`Policy::tries`] wrong ones in a row it locks out for
//! [`Policy::wait`], twice as long each lockout after (up to
//! [`Policy::most`], and back to the first once let in); [`LoginView`]
//! then draws the lockout screen, the time left counting down, instead
//! of the form.
//!
//! [`Logout`] is a confirm to log out: Log out or Stay, and, if given a
//! time, a countdown that logs out when it runs out (an idle session,
//! say). [`LogoutView`] draws it.
//!
//! With the `passphrase` feature, [`Passphrase`] keeps a passphrase as an
//! Argon2 hash (a PHC string, to store) and checks one against it.
//!
//! ```
//! use std::time::{Duration, Instant};
//! use i3tui_widgets::auth::{Attempt, Login, Policy};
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

#[cfg(feature = "passphrase")]
pub use i3tui_text::auth::Passphrase;
pub use i3tui_text::auth::{Attempt, Focus, Login, Logout, LogoutAnswer, Policy, countdown};

use i3tui_tiles::Theme;
use i3tui_tiles::text;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Widget};

/// The width of the screens' boxes.
const WIDE: u16 = 44;

/// A box of `height` rows centred in `area`, cleared, its border in
/// `colour` and `title` on it: the room inside.
fn framed(
    area: Rect,
    height: u16,
    title: &str,
    edge: Style,
    theme: &Theme,
    buf: &mut Buffer,
) -> Rect {
    let width = WIDE.min(area.width);
    let height = height.min(area.height);
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    Clear.render(at, buf);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(edge)
        .title(format!(" {title} "))
        .title_style(edge.add_modifier(Modifier::BOLD))
        .style(theme.plain());
    let inner = block.inner(at);
    block.render(at, buf);
    inner
}

/// `text` centred on row `y` of `inside`.
fn centred(buf: &mut Buffer, inside: Rect, y: u16, text: &str, style: Style) {
    if y >= inside.bottom() {
        return;
    }
    let width = u16::try_from(text::width(text))
        .unwrap_or(u16::MAX)
        .min(inside.width);
    buf.set_stringn(
        inside.x + (inside.width - width) / 2,
        y,
        text,
        usize::from(width),
        style,
    );
}

/// Draws a [`Login`] centred in an area: its form, or while locked out,
/// the lockout screen. Where the cursor goes is [`LoginView::draw`]'s
/// answer.
pub struct LoginView<'a> {
    login: &'a Login,
    theme: &'a Theme,
    now: Instant,
    focused: bool,
}

impl<'a> LoginView<'a> {
    /// `login` in `theme`, as at `now` (the lockout's time left).
    #[must_use]
    pub const fn new(login: &'a Login, theme: &'a Theme, now: Instant) -> Self {
        Self {
            login,
            theme,
            now,
            focused: true,
        }
    }

    /// Whether it has the focus: its cursor shown.
    #[must_use]
    pub const fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Draws it into `area`: where the cursor goes, in a field.
    pub fn draw(self, area: Rect, buf: &mut Buffer) -> Option<Position> {
        if area.width < 20 || area.height < 7 {
            return None;
        }
        if let Some(left) = self.login.locked(self.now) {
            self.draw_lockout(area, left, buf);
            return None;
        }
        let login = self.login;
        let theme = self.theme;
        let edge = Theme::coloured(theme.focused);
        // A blank, Username, a blank, Password, a line for what went
        // wrong, inside its edges.
        let inside = framed(area, 7, login.title(), edge, theme, buf);
        let label_width = 10;
        let room = usize::from(inside.width.saturating_sub(label_width + 2));
        let mut y = inside.y + 1;
        let mut cursor = None;
        let mut field = |buf: &mut Buffer, y: u16, label: &str, text: String, here: bool| {
            let x = inside.x + 1;
            buf.set_stringn(x, y, label, usize::from(label_width), theme.dim());
            let style = if here {
                Theme::coloured(theme.text).add_modifier(Modifier::UNDERLINED)
            } else {
                theme.plain().add_modifier(Modifier::UNDERLINED)
            };
            let at = x + label_width;
            buf.set_stringn(at, y, " ".repeat(room), room, style);
            let (shown, x) = i3tui_tiles::text::scrolled(&text, text.len(), room);
            buf.set_stringn(at, y, &shown, room, style);
            if here {
                cursor = Some(Position::new(at + u16::try_from(x).unwrap_or(0), y));
            }
        };
        field(
            buf,
            y,
            "Username",
            login.user(),
            login.focus() == Focus::User,
        );
        y += 2;
        let dots = if theme.glyphs.cursor.is_ascii() {
            '*'
        } else {
            '•'
        };
        let hidden: String = std::iter::repeat_n(dots, login.secret_len()).collect();
        field(buf, y, "Password", hidden, login.focus() == Focus::Secret);
        y += 1;
        if let Some((error, text)) = login.message() {
            let style = if error {
                Theme::coloured(theme.danger)
            } else {
                theme.dim()
            };
            buf.set_stringn(inside.x + 1, y, text, usize::from(inside.width - 2), style);
        }
        cursor.filter(|_| self.focused)
    }

    /// The lockout screen: why, and the time left counting down.
    fn draw_lockout(&self, area: Rect, left: Duration, buf: &mut Buffer) {
        let theme = self.theme;
        let danger = Theme::coloured(theme.danger);
        let inside = framed(area, 9, "Locked out", danger, theme, buf);
        let mut y = inside.y + 1;
        centred(buf, inside, y, "Too many wrong tries.", theme.plain());
        y += 2;
        centred(
            buf,
            inside,
            y,
            &format!("Try again in {}", countdown(left)),
            danger.add_modifier(Modifier::BOLD),
        );
        y += 1;
        // The time left as a bar draining.
        let whole = self.login.lockout_length().unwrap_or(left);
        let width = inside.width.saturating_sub(6);
        let fraction = if whole.is_zero() {
            0.0
        } else {
            (left.as_secs_f64() / whole.as_secs_f64()).clamp(0.0, 1.0)
        };
        let filled = u16::try_from(crate::num::to_usize((f64::from(width) * fraction).ceil()))
            .unwrap_or(width);
        let bar: String = (0..width)
            .map(|at| if at < filled { '━' } else { '─' })
            .collect();
        if y >= inside.bottom() {
            return;
        }
        let bar_x = inside.x + (inside.width - width) / 2;
        buf.set_stringn(bar_x, y, &bar, usize::from(width), theme.dim());
        buf.set_stringn(
            bar_x,
            y,
            bar.chars().take(usize::from(filled)).collect::<String>(), // ascii: one-cell blocks
            usize::from(filled),
            danger,
        );
        y += 2;
        let next = countdown(self.login.next_wait());
        centred(
            buf,
            inside,
            y,
            &format!("lockout {} · the next lasts {next}", self.login.lockouts()),
            theme.dim(),
        );
    }
}

/// Draws a [`Logout`] centred in an area.
pub struct LogoutView<'a> {
    logout: &'a Logout,
    theme: &'a Theme,
    now: Instant,
}

impl<'a> LogoutView<'a> {
    /// `logout` in `theme`, as at `now` (its countdown).
    #[must_use]
    pub const fn new(logout: &'a Logout, theme: &'a Theme, now: Instant) -> Self {
        Self { logout, theme, now }
    }
}

impl Widget for LogoutView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let _ = self.drawn(area, buf);
    }
}

impl LogoutView<'_> {
    /// Draws it in `area`: where its buttons went, for a click
    /// ([`Logout::click`]).
    pub fn drawn(self, area: Rect, buf: &mut Buffer) -> crate::button::Hits {
        if area.width < 20 || area.height < 7 {
            return crate::button::Hits::default();
        }
        let logout = self.logout;
        let theme = self.theme;
        let edge = Theme::coloured(theme.focused);
        // Wrapped to the box as wide as the area lets it be, its edges
        // and a cell each side left.
        let lines = crate::dialog::wrapped(logout.message(), usize::from(WIDE.min(area.width) - 4));
        let message = if logout.message().is_empty() {
            0
        } else {
            lines.len() + 1
        };
        let countdown_rows = if logout.counts_down() { 2 } else { 0 };
        let rows = u16::try_from(message)
            .unwrap_or(u16::MAX)
            .saturating_add(4 + countdown_rows);
        let inside = framed(area, rows.saturating_add(2), "Log out", edge, theme, buf);
        let mut y = inside.y + 1;
        let question = if logout.user().is_empty() {
            "Log out?".to_owned()
        } else {
            format!("Log out {}?", logout.user())
        };
        buf.set_stringn(
            inside.x + 1,
            y,
            &question,
            usize::from(inside.width - 2),
            theme.plain().add_modifier(Modifier::BOLD),
        );
        y += 2;
        if !logout.message().is_empty() {
            for line in &lines {
                if y >= inside.bottom() {
                    break;
                }
                buf.set_stringn(
                    inside.x + 1,
                    y,
                    line,
                    usize::from(inside.width - 2),
                    theme.dim(),
                );
                y += 1;
            }
            y += 1;
        }
        if let Some(left) = logout.left(self.now).filter(|_| y < inside.bottom()) {
            buf.set_stringn(
                inside.x + 1,
                y,
                format!("Logging out in {}", countdown(left)),
                usize::from(inside.width - 2),
                Theme::coloured(theme.focused),
            );
            y += 2;
        }
        crate::button::Buttons::new(&["Log out", "Stay"])
            .chosen(Some(logout.button()))
            .styles(edge, theme.plain())
            .align(crate::button::Align::Right)
            .draw(
                buf,
                Rect::new(
                    inside.x,
                    inside.y,
                    inside.width.saturating_sub(2),
                    inside.height,
                ),
                inside.x,
                y.min(inside.bottom().saturating_sub(1)),
            )
    }
}

/// What says whether a name and a passphrase are right.
pub type Check = dyn Fn(&str, &str) -> bool;

/// A login as a part of a pane, with its keys: always typing; Tab or an
/// arrow the other field, Enter the password or, from it, log in. Who was let in is
/// kept for the application to take ([`LoginWidget::take_granted`]).
pub struct LoginWidget<A: i3tui_tiles::App = i3tui_tiles::NoApp> {
    login: Login,
    check: Box<Check>,
    theme: Theme,
    at: Option<Position>,
    granted: Option<String>,
    /// The countdown last drawn, while locked out.
    shown: Option<String>,
    actions: std::rc::Rc<i3tui_tiles::actions::Actions<Self, A>>,
}

impl<A: i3tui_tiles::App> LoginWidget<A> {
    /// `login` in `theme`, `check` saying whether a name and passphrase
    /// are right.
    #[must_use]
    pub fn new(login: Login, check: impl Fn(&str, &str) -> bool + 'static, theme: Theme) -> Self {
        Self {
            login,
            check: Box::new(check),
            theme,
            at: None,
            granted: None,
            shown: None,
            actions: std::rc::Rc::new(Self::actions()),
        }
    }

    /// Its login.
    #[must_use]
    pub const fn login(&self) -> &Login {
        &self.login
    }

    /// Its login, to change.
    pub const fn login_mut(&mut self) -> &mut Login {
        &mut self.login
    }

    /// Who was let in, once: taken.
    pub const fn take_granted(&mut self) -> Option<String> {
        self.granted.take()
    }

    fn actions() -> i3tui_tiles::actions::Actions<Self, A> {
        use i3tui_tiles::Bind;
        i3tui_tiles::actions::Actions::new("login")
            .mode(i3tui_tiles::ModeMap::new("login", "LOGIN").text())
            .bind_all(
                [
                    Bind::act("Tab", "next", "the other field"),
                    Bind::act("Down", "next", "the other field"),
                    Bind::act("Shift+Tab", "next", "the other field"),
                    Bind::act("Up", "next", "the other field"),
                    Bind::act("Backspace", "backspace", "delete before the cursor"),
                    Bind::act("Enter", "enter", "the password; from it, log in"),
                ],
                Self::key,
            )
    }

    fn key(
        &mut self,
        act: &i3tui_tiles::Act,
        pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        let login = &mut self.login;
        match act.action.as_str() {
            "type" => {
                if let Some(c) = act.text {
                    login.type_char(c);
                }
            }
            "next" => login.next(),
            "backspace" => login.backspace(),
            "enter" if login.focus() == Focus::User => login.next(),
            _ => match login.submit(Instant::now(), &self.check) {
                Attempt::Granted(user) => {
                    pane.say("logged in");
                    self.granted = Some(user);
                }
                Attempt::LockedOut { .. } => pane.say("locked out"),
                Attempt::Waiting { left } => {
                    pane.say(format!("locked out: try again in {}", countdown(left)));
                }
                Attempt::Denied { .. } | Attempt::Empty => {}
            },
        }
        i3tui_tiles::Outcome::Handled
    }
}

impl<A: i3tui_tiles::App> i3tui_tiles::widget::Widget<A> for LoginWidget<A> {
    fn set_theme(&mut self, theme: &i3tui_tiles::Theme) {
        self.theme = *theme;
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, view: &i3tui_tiles::PaneView<'_>) {
        let now = Instant::now();
        self.shown = self.login.locked(now).map(countdown);
        self.at = LoginView::new(&self.login, &self.theme, now)
            .focused(view.focused)
            .draw(area, buf);
    }

    fn keymaps(&self) -> i3tui_tiles::Keymaps {
        self.actions.keymaps()
    }

    fn act(
        &mut self,
        act: &i3tui_tiles::Act,
        pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        if act.action == "type" {
            return self.key(act, pane);
        }
        let actions = std::rc::Rc::clone(&self.actions);
        actions.run(self, act, pane)
    }

    fn cursor(&self) -> Option<Position> {
        self.at
    }

    /// Locked out: once a second, as its countdown changes (or ends).
    fn stale(&self) -> bool {
        self.login.locked(Instant::now()).map(countdown) != self.shown
    }

    fn status(&self) -> Option<String> {
        self.login
            .locked(Instant::now())
            .map(|left| format!("locked out {}", countdown(left)))
    }
}

/// A logout as a part of a pane, with its keys: Tab the other button,
/// Enter, Esc to stay. Its answer is kept for the application to take
/// ([`LogoutWidget::take_answer`]), a countdown run out answering
/// [`LogoutAnswer::LogOut`].
pub struct LogoutWidget<A: i3tui_tiles::App = i3tui_tiles::NoApp> {
    logout: Logout,
    theme: Theme,
    answer: Option<LogoutAnswer>,
    /// The countdown last drawn.
    shown: Option<String>,
    /// Where its buttons were drawn, in its own cells.
    hits: crate::button::Hits,
    actions: std::rc::Rc<i3tui_tiles::actions::Actions<Self, A>>,
}

impl<A: i3tui_tiles::App> LogoutWidget<A> {
    /// `logout` in `theme`.
    #[must_use]
    pub fn new(logout: Logout, theme: Theme) -> Self {
        Self {
            logout,
            theme,
            answer: None,
            shown: None,
            hits: crate::button::Hits::default(),
            actions: std::rc::Rc::new(Self::actions()),
        }
    }

    /// Its answer, once given: taken.
    pub const fn take_answer(&mut self) -> Option<LogoutAnswer> {
        self.answer.take()
    }

    fn actions() -> i3tui_tiles::actions::Actions<Self, A> {
        use i3tui_tiles::Bind;
        i3tui_tiles::actions::Actions::new("logout")
            .mode(i3tui_tiles::ModeMap::new("logout", "LOGOUT"))
            .bind_all(
                [
                    Bind::act("Tab", "next", "the other button"),
                    Bind::act("Left", "next", "the other button"),
                    Bind::act("Right", "next", "the other button"),
                    Bind::act("Enter", "enter", "the button chosen"),
                    Bind::act("Esc", "stay", "stay logged in"),
                ],
                Self::key,
            )
    }

    fn key(
        &mut self,
        act: &i3tui_tiles::Act,
        pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        let answer = match act.action.as_str() {
            "next" => {
                self.logout.next_button();
                return i3tui_tiles::Outcome::Handled;
            }
            "enter" => self.logout.enter(),
            _ => self.logout.escape(),
        };
        self.answered(answer, pane)
    }

    /// `answer` given: said, kept for the application.
    fn answered(
        &mut self,
        answer: LogoutAnswer,
        pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        pane.say(match answer {
            LogoutAnswer::LogOut => "logged out",
            LogoutAnswer::Stay => "staying",
        });
        self.logout.stop_countdown();
        self.answer = Some(answer);
        i3tui_tiles::Outcome::Handled
    }
}

impl<A: i3tui_tiles::App> i3tui_tiles::widget::Widget<A> for LogoutWidget<A> {
    fn set_theme(&mut self, theme: &i3tui_tiles::Theme) {
        self.theme = *theme;
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _view: &i3tui_tiles::PaneView<'_>) {
        let now = Instant::now();
        if self.logout.due(now) && self.answer.is_none() {
            self.logout.stop_countdown();
            self.answer = Some(LogoutAnswer::LogOut);
        }
        self.shown = self.logout.left(now).map(countdown);
        self.hits = LogoutView::new(&self.logout, &self.theme, now)
            .drawn(area, buf)
            .relative_to(Position::new(area.x, area.y));
    }

    /// A click on a button presses it.
    fn click(
        &mut self,
        at: Position,
        pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        match self.hits.at(at).map(|button| self.logout.choose(button)) {
            Some(answer) => self.answered(answer, pane),
            None => i3tui_tiles::Outcome::Ignored,
        }
    }

    fn keymaps(&self) -> i3tui_tiles::Keymaps {
        self.actions.keymaps()
    }

    fn act(
        &mut self,
        act: &i3tui_tiles::Act,
        pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        let actions = std::rc::Rc::clone(&self.actions);
        actions.run(self, act, pane)
    }

    /// Counting down: once a second, as its time left changes.
    fn stale(&self) -> bool {
        self.logout.left(Instant::now()).map(countdown) != self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(width: u16, height: u16, draw: impl FnOnce(&mut Buffer)) -> Vec<String> {
        let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
        draw(&mut buf);
        (0..height)
            .map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    fn right(user: &str, secret: &str) -> bool {
        user == "ada" && secret == "pass"
    }

    #[test]
    fn small_areas_draw_without_panicking() {
        let theme = Theme::default();
        let now = Instant::now();
        let mut locked = Login::new("Login").with_user("ada");
        for _ in 0..3 {
            locked.type_str("nope");
            let _ = locked.submit(now, right);
        }
        assert!(locked.locked(now).is_some());
        let logout = Logout::new("ada")
            .with_message("Unsaved work in two panes will be kept for you, and more words to wrap.")
            .after(Duration::from_secs(30), now);
        for width in [20, 24, 40] {
            for height in 7..14 {
                screen(width, height, |buf| {
                    let area = buf.area;
                    let _ = LoginView::new(&locked, &theme, now).draw(area, buf);
                    LogoutView::new(&logout, &theme, now).render(area, buf);
                });
            }
        }
    }

    #[test]
    fn the_form_hides_the_passphrase_and_the_lockout_counts_down() {
        let theme = Theme::default();
        let now = Instant::now();
        let mut login = Login::new("Sign in").with_user("ada");
        login.type_str("abc");
        let shown = screen(50, 12, |buf| {
            let cursor = LoginView::new(&login, &theme, now).draw(buf.area, buf);
            assert!(cursor.is_some(), "in the passphrase");
        });
        let all = shown.join("\n");
        assert!(all.contains(" Sign in "), "{all}");
        assert!(all.contains("ada"), "{all}");
        assert!(all.contains("•••") && !all.contains("abc"), "{all}");
        assert!(
            all.contains("Username") && all.contains("Password"),
            "{all}"
        );
        assert!(!all.contains("[ "), "no buttons: {all}");
        for _ in 0..3 {
            login.type_str("x");
            let _ = login.submit(now, right);
        }
        let shown = screen(50, 12, |buf| {
            let cursor = LoginView::new(&login, &theme, now + Duration::from_millis(500))
                .draw(buf.area, buf);
            assert!(cursor.is_none(), "no field");
        });
        let all = shown.join("\n");
        assert!(all.contains(" Locked out "), "{all}");
        assert!(all.contains("Try again in 0:30"), "{all}");
        assert!(all.contains("the next lasts 1:00"), "{all}");
    }

    #[test]
    fn a_wrong_try_is_said_inside_the_box_and_a_narrow_logout_keeps_its_words() {
        let theme = Theme::default();
        let now = Instant::now();
        let mut login = Login::new("Sign in").with_user("ada");
        login.type_str("x");
        let _ = login.submit(now, right);
        let (_, said) = login.message().unwrap_or_default();
        // Its start: a long one is cut at the box's edge.
        let said = i3tui_tiles::text::cut(said, 12);
        let shown = screen(50, 12, |buf| {
            let _ = LoginView::new(&login, &theme, now).draw(buf.area, buf);
        });
        let row = shown.iter().position(|row| row.contains(said));
        let edge = shown.iter().rposition(|row| row.contains('└'));
        assert!(
            row.is_some_and(|row| edge.is_some_and(|edge| row < edge)),
            "{}",
            shown.join("\n")
        );
        let logout = Logout::new("ada")
            .with_message("Your programs keep running after you log out of this one.");
        let all = screen(24, 14, |buf| {
            LogoutView::new(&logout, &theme, now).render(buf.area, buf);
        })
        .join(" ");
        for word in ["programs", "running", "after", "log", "this", "one."] {
            assert!(all.contains(word), "{word}: {all}");
        }
    }

    #[test]
    fn a_logout_counts_down_and_is_due_at_zero() {
        let theme = Theme::default();
        let now = Instant::now();
        let mut logout = Logout::new("ada")
            .with_message("Your programs keep running.")
            .after(Duration::from_secs(10), now);
        assert!(!logout.due(now));
        assert!(logout.due(now + Duration::from_secs(10)));
        assert_eq!(logout.enter(), LogoutAnswer::LogOut);
        logout.next_button();
        assert_eq!(logout.enter(), LogoutAnswer::Stay);
        assert_eq!(logout.escape(), LogoutAnswer::Stay);
        let all = screen(50, 14, |buf| {
            LogoutView::new(&logout, &theme, now).render(buf.area, buf);
        })
        .join("\n");
        for text in [
            "Log out ada?",
            "keep running",
            "Logging out in 0:10",
            "[ Log out ] [ Stay ]",
        ] {
            assert!(all.contains(text), "{text}: {all}");
        }
    }
}
