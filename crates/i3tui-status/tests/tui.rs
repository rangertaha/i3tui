//! `--tui` in the app's test terminal: the blocks on one row at the
//! right, and a click on one reaching its block with i3bar's button.
#![allow(clippy::unwrap_used, reason = "tests write as they like")]

use std::time::Duration;

use i3tui_app::testing::Terminal;
use i3tui_status::block::{Click, Every, Polled, Shown, Tone};
use i3tui_status::engine::{Configured, Engine};
use i3tui_status::tui;
use i3tui_theme::Theme;

/// Says how many clicks it heard, and the last one's button.
struct Clicks {
    heard: u32,
    button: u32,
}

impl Polled for Clicks {
    fn read(&mut self) -> Vec<Shown> {
        let text = format!("clicks {} b{}", self.heard, self.button);
        let tone = if self.heard > 0 {
            Tone::Warning
        } else {
            Tone::Plain
        };
        vec![Shown::new(text).tone(tone)]
    }

    fn click(&mut self, click: &Click) {
        self.heard += 1;
        self.button = click.button;
    }
}

/// Always says the same.
struct Fixed(&'static str);

impl Polled for Fixed {
    fn read(&mut self) -> Vec<Shown> {
        vec![Shown::new(self.0)]
    }
}

fn configured(name: &str, polled: impl Polled + 'static) -> Configured {
    Configured {
        name: name.to_owned(),
        separator: true,
        min_width: None,
        block: Box::new(Every {
            polled,
            every: Duration::from_secs(60),
        }),
    }
}

#[test]
fn the_blocks_show_on_one_row_and_clicks_reach_them() {
    let engine = Engine::new(vec![
        configured(
            "clicks",
            Clicks {
                heard: 0,
                button: 0,
            },
        ),
        configured("time", Fixed("12:00")),
    ]);
    let builder = tui::app(engine, &Theme::default(), i3tui_runtime::Runtime::new());
    let mut terminal = Terminal::app(builder, 50, 3).unwrap();
    let screen = terminal.until(|s| s.contains("clicks 0 b0"));
    let first = screen.lines().next().unwrap();
    assert!(first.ends_with(" clicks 0 b0 │ 12:00"), "{screen}");
    let x = u16::try_from(first.find("clicks").unwrap()).unwrap();
    terminal.click(x, 0);
    terminal.until(|s| s.contains("clicks 1 b1"));
    terminal.right_click(x + 2, 0);
    terminal.until(|s| s.contains("clicks 2 b3"));
    terminal.wheel(x, 0, true);
    terminal.until(|s| s.contains("clicks 3 b5"));
    // A click on the other block isn't this one's.
    terminal.click(48, 0);
    let screen = terminal.until(|s| s.contains("12:00"));
    assert!(screen.contains("clicks 3 b5"), "{screen}");
}
