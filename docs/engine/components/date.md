# Date

*Choosing and entering · from i3tui-widgets*

A day (and a time) picked on a month's calendar, with presets and typed
dates.

![a day picked on a month](../../img/shots/widget-date.svg)

## Usage

```rust
DatePickerWidget::new(DatePicker::new(today), theme)
```

`today` is a day number: seconds since the epoch divided by
`i3tui_tiles::time::DAY`.

## Keys

```{include} ../../engine/keys/widget-date.md
```
