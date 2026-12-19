# Login

*Dialogs and screens · from i3tui-widgets*

A passphrase typed hidden; locked out after wrong tries, counting down;
a logout confirm with a countdown. With the `passphrase` feature,
`Passphrase` keeps the passphrase as an Argon2 hash.

![a login](../../img/shots/widget-login.svg)

![locked out after wrong tries](../../img/shots/widget-lockout.svg)

![a logout confirm counting down](../../img/shots/widget-logout.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::auth::{Login, LoginWidget, Passphrase};
# fn main() -> Result<(), String> {
# use i3tui::tiles::Theme;
# let theme = Theme::default();
let kept = Passphrase::new("open sesame")?;
let check = move |user: &str, secret: &str| user == "ada" && kept.verify(secret);
# let _: Box<dyn Widget> = Box::new(
LoginWidget::new(Login::new("Login"), check, theme)
# );
# Ok(())
# }
```

```rust
# use i3tui::tiles::widget::Widget;
# use std::time::{Duration, Instant};
# use i3tui::widgets::auth::{Logout, LogoutWidget};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let now = Instant::now();
# let _: Box<dyn Widget> = Box::new(
LogoutWidget::new(
    Logout::new("ada")
        .with_message("Your panes keep running; log in again to see them.")
        .after(Duration::from_secs(60), now),
    theme,
)
# );
```

## Keys

```{include} ../../engine/keys/widget-login.md
```
