# Dialog

*Dialogs and screens · from i3tui-widgets*

An alert, a confirm or a prompt, centred over what is behind, answered
with a typed `dialog::Answer`.

![a confirm over what is behind](../../img/shots/widget-dialog.svg)

## Usage

```rust
# use i3tui::widgets::dialog::Dialog;
Dialog::confirm("Delete", "Delete Ada Okafor? It cannot be undone.").dangerous()
# ;
```
