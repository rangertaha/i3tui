# Range

*Choosing and entering · from i3tui-widgets*

A range of days on two months side by side, from a preset (the last
seven days here) or picked.

![a range of days on two months](../../img/shots/widget-range.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::datepick::{RangePicker, RangePickerWidget};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let today = 20_000;
let mut range = RangePicker::new(today);
range.preset(7);
# let _: Box<dyn Widget> = Box::new(
RangePickerWidget::new(range, theme)
# );
```

## Keys

```{include} ../../engine/keys/widget-range.md
```
