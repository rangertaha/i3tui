# How it fits together

![The kernel, its modules, a key press to a frame, the tiling system and the components](../diagrams/i3tui.svg)

The diagram's source is `docs/diagrams/i3tui.dia`, made by `docs/diagrams/make_dia.py`. Open it in Dia to rearrange it.

## Crates and modules

Every module depends on the kernel, and the kernel depends on nothing that touches the terminal. The runner, `i3tui-app`, is the only part that does terminal I/O.

## A key press to a frame

1. The runner reads every pending input event.
2. The kernel sends each one to the focused container, then up through its ancestors until one handles it.
3. A handler updates state through a hook, which marks its container dirty.
4. The scheduler collects every change into one frame.
5. Only dirty containers render again. Layout is cached, so unchanged subtrees are skipped.
6. Changed rects are drawn into the buffer, and only changed cells go to the terminal, in one synchronized write.

Slow work, like reading files or fetching data, runs off the UI thread and comes back as an event.

## The tiling system

Tiling is a container whose state is an i3 tree. Its children are workspaces, splits and panes, and each of those is a container. i3 commands are state updates on that tree, sent on the message bus. So a pane can hold a Card, and a Card can hold a tiling container.
