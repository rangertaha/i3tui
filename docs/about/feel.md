# How it feels

Speed is half of it. These are the rules every component keeps, so an app feels right without tuning.

- Every key and click shows something in the next frame: focus moves, a button presses, a character appears. Slow work shows a spinner right away.
- The keys people know work everywhere: Tab, arrows, Enter, Esc, Space, PageUp and PageDown. vim keys work in lists, tables and trees.
- `?` shows the keys of whatever has focus. The leader key shows what can come next.
- The mouse works by default: click to focus and press, wheel to scroll, drag to resize splits.
- Resizing never loses your place: state, scroll and focus are kept across breakpoints.
- It looks right with the default theme, imux's look, and nothing draws outside its box or leaves marks after a resize.
- No meaning by colour alone. `NO_COLOR` works, 16 colours work, no Nerd Font needed.
- Motion is small and can be turned off: `I3TUI_REDUCED_MOTION=1` stops shimmer and animated spinners.
- A component that panics shows the error in its own box. The rest of the app keeps going.
