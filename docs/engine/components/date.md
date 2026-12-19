# Date

*Choosing and entering · from i3tui-widgets*

A day (and a time) picked on a month's calendar, with presets and typed
dates.

![a day picked on a month](../../img/shots/widget-date.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::datepick::{DatePicker, DatePickerWidget};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let today = 20_000;
# let _: Box<dyn Widget> = Box::new(
DatePickerWidget::new(DatePicker::new(today), theme)
# );
```

`today` is a day number: seconds since the epoch divided by
`i3tui_tiles::time::DAY`. The calendar stays in the years 0 to 9999,
the ones a typed date takes, so a step past 9999-12-31 stays there.

## Keys

```{include} ../../engine/keys/widget-date.md
```
