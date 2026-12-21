# apps

Small apps that live in a pane: a chat, notes, and a pane made from widgets by a script. Each one is its own example.

## Chat

![imux: the chat, people on the session, their messages and status](../../img/look/chat.svg)

A shell on the left, the chat on the right with a heavy `focused` line: messages with their times (`19:42 demo: build is green on develop`, `19:43 demo: taking the mesh tests next`, `19:43 demo: ping me if the cluster run fails`), a status line (`19:42`, then a long dash, then `demo is demo now`, drawn with the same dash imux draws), people on the session, and a box to type in. The mode chip says `I`, for input.

```text
Split::h
├── Pane "shell"  TextView (prompt, recorded)
└── Pane "chat"   Card
                  ├── LogView (messages, follows)
                  ├── List (people and status)
                  └── Input (focused)
```

## Notes

![imux: notes, kept with the session, found by their titles](../../img/look/notes.svg)

A `Picker` over notes by title (`ideas for the bar` picked), the note shown in the preview at the right. Behind it, a shell with `bash: _imux_hook: command not found` and the prompt.

## Tasks

![imux: a Rune script's pane, drawn from widgets](../../img/look/tasks.svg)

A pane drawn from widgets by a script: `Tasks: 0 running, 2 run`, a `List` of tasks (`build`, `test`, `disk`), a `StreamTable` of runs (`TASK  RESULT  EXIT  SAID`, `test  failed  1  1 faile...`, `build  ok  0  built`), and a `Progress` bar. The bar shows `⚑2`: two notices. In i3tui this is the Rune example: the pane is a [Rune component](../../rune/apps.md), so the same file draws it in both.

```rune
// examples/imux/tasks.rn
fn tasks(cx, _) {
    let runs = cx.use_feed(feeds::task_runs());
    Container::new()
        .child(Text::new(`Tasks: ${runs.running()} running, ${runs.done()} run`))
        .child(Row::new()
            .child(Col::new(3).child(Card::new().title("Tasks").child(List::new(["build", "test", "disk"]))))
            .child(Col::new(9).child(Card::new().title("Runs").child(
                StreamTable::new(runs.rows()).columns(["TASK", "RESULT", "EXIT", "SAID"])))))
}
```

## Fixed data

Clocks: chat `19:43`, notes `19:43`, tasks `00:16`. Messages, people, notes, tasks and runs read from each screenshot.

## Cells that may differ

None.

## Keys to try

In the chat, type and `Enter` sends, `Esc` leaves the box. In notes, type to find, `Enter` opens. In tasks, `Enter` on a task runs it.
