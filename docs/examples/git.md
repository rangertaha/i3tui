# Git client

A git client in the spirit of lazygit, built on the tiling module. Status, branches, log and diff are panes in an i3 tree, with i3 keys, a leader key and the command line. It shows off tiling as containers: the same tree is a split at md and up, and tabs below.

## The screen

At 100 columns (md), two columns of panes, the command line open at the bottom:

```text
 1 i3tui        2 imux                        main ↑2 ↓0   NORMAL   :w commit  :push  ? help        
────────────────────────────────────────────────────────────────────────────────────────────────────
┏━ Status ━━━━━━━━━━━━━━━━━━━┓┌─ Log ──────────────────────────────────────────────────────────────┐
┃ M kernel/src/lib.rs        ┃│ ▶ a1b2c3d  Added the kernel's hooks            2h                  │
┃ M docs/index.md            ┃│   9f8e7d6  Renamed the ctm crates to i3tui      1d                 │
┃ ? docs/examples/           ┃│   5a4b3c2  Added the docs site                  1d                 │
┃                            ┃│                                                                    │
┃ staged 0  changed 2  new 1 ┃│                                                                    │
┃                            ┃└────────────────────────────────────────────────────────────────────┘
┃                            ┃┌─ Diff  kernel/src/lib.rs ──────────────────────────────────────────┐
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛│ @@ -12,6 +12,9 @@ pub struct Kernel {                              │
┌─ Branches ─────────────────┐│    tree: Tree,                                                     │
│ ▶ main                     ││ +  hooks: Slab<HookState>,                                         │
│   kernel-hooks             ││ +  dirty: DirtySet,                                                │
│   docs-site                ││ -  // TODO                                                         │
│   origin/main              ││    scheduler: Scheduler,                                           │
│                            ││                                                                    │
│                            ││                                                                    │
└────────────────────────────┘└────────────────────────────────────────────────────────────────────┘
────────────────────────────────────────────────────────────────────────────────────────────────────
 :commit -m "Added the kernel's hooks"█                                                             
```

At 60 columns (sm), the left column turns into tabs and the diff stacks under the focused pane:

```text
 i3tui       main ↑2              NORMAL   ? help           
────────────────────────────────────────────────────────────
 [Status]  Branches  Log  Diff                              
                                                            
┏━ Status ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ M kernel/src/lib.rs                                      ┃
┃ M docs/index.md                                          ┃
┃ ? docs/examples/                                         ┃
┃                                                          ┃
┃ staged 0  changed 2  new 1                               ┃
┃                                                          ┃
┃                                                          ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
┌─ Diff  lib.rs ───────────────────────────────────────────┐
│ +  hooks: Slab<HookState>,                               │
│ +  dirty: DirtySet,                                      │
│ -  // TODO                                               │
│                                                          │
│                                                          │
│                                                          │
└──────────────────────────────────────────────────────────┘
 a stage   c commit   Tab next pane   1..4 tab              
```

At 40 columns (xs), one pane at a time, as tabs:

```text
 i3tui       main ↑2         ?          
────────────────────────────────────────
 [Status]  Branches  Log  Diff  ›       
┏━ Status ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ M kernel/lib.rs                      ┃
┃ M docs/index.md                      ┃
┃ ? docs/examples/                     ┃
┃                                      ┃
┃ staged 0  changed 2                  ┃
┃                                      ┃
┃                                      ┃
┃                                      ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 a stage  c commit  [ ] tabs            
```

At lg and up the diff gets its own column, side by side. At xl a fourth column shows the commit's files.

## Container tree

```text
App
├── Tiling                                  module: i3tui-tiles
│   ├── Workspace "1 i3tui     "
│   │   └── Split::h().below(Md, Tabbed)
│   │       ├── Split::v().below(Sm, Tabbed)
│   │       │   ├── Pane "Status" ── StatusList
│   │       │   └── Pane "Branches" ── List
│   │       └── Split::v().below(Sm, Stacked)
│   │           ├── Pane "Log" ── Table (virtualized)
│   │           └── Pane "Diff" ── Reader (highlighted)
│   └── Workspace "2 imux"                  same tree, another repo
├── StatusBar                               module: chrome
└── CommandLine                             module: chrome, `:` commands
```

## Code sketch

```rust
fn main() -> i3tui::Result<()> {
    App::builder()
        .module(Tiling::from_config("git.conf"))   // i3 grammar, see below
        .module(StatusBar::default())
        .module(CommandLine::default().commands(git_commands()))
        .root(component(git, Repo::open(".")?))
        .run()
}

fn git(cx: &mut Cx, repo: &Repo) -> Element {
    let status = cx.use_feed(GitStatus::watch(repo));     // inotify on .git, on tokio
    let selected = cx.use_state(|| None::<PathBuf>);

    Tiling::workspace(repo.name())
        .child(
            Split::h().below(Md, Tabbed)
                .child(Split::v().below(Sm, Tabbed)
                    .child(Pane::new("Status", component(status_list, (status.clone(), selected))))
                    .child(Pane::new("Branches", component(branches, repo.clone()))))
                .child(Split::v().below(Sm, Stacked)
                    .child(Pane::new("Log", component(log, repo.clone())))
                    .child(Pane::new("Diff", component(diff, (repo.clone(), selected.get()))))),
        )
        .into()
}

fn status_list(cx: &mut Cx, (status, selected): &(Feed<Status>, State<Option<PathBuf>>)) -> Element {
    let bus = cx.use_bus();
    let selected = *selected;
    List::new(status.latest().entries())
        .row(|e| format!("{} {}", e.code(), e.path().display()))
        .on_change(move |e| selected.set(Some(e.path())))
        .on_key('a', move |e| bus.send(GitCommand::Stage(e.path())))
        .on_key('c', move |_| bus.send(GitCommand::OpenCommit))
        .into()
}
```

The tiling config, in the i3 grammar with the breakpoint forms added:

```text
workspace 1 layout splith
layout tabbed below md
bindsym $mod+a exec stage
bindsym $mod+c exec commit
bindsym $mod+Return focus diff
```

## Keys

| key | does |
|---|---|
| `$mod+h/j/k/l` | move focus between panes (i3), or bare `h j k l` in COMMAND mode |
| `1` to `4` | switch tabs below md |
| `a` | stage the file |
| `c` | write a commit message in the command line |
| `:` | open the command line (`:push`, `:pull`, `:checkout NAME`) |
| `$mod+Space` | the leader key, shows what comes next |
| `$mod+f` | make the focused pane full screen |
| `?` | keys for what has focus |

## State and data

- The repo's status is a feed that watches `.git` on tokio and re-reads only when something changed there.
- The log and diff run `git` work in the background; their panes show a spinner until it lands.
- Which file is selected is state at the root, passed to the diff as props.
- The tiling tree, focus and layout overrides are the Tiling module's state, saved with the session.

## Speed

- The log is a virtualized Table, so a repo with 200k commits pages as fast as one with 20. Rows are read in pages as you scroll.
- Diffs are highlighted for the visible lines only, and cached per file and blob.
- Crossing a breakpoint only changes layouts. No pane re-renders unless its own state changed.

## Uses

Tiling, Pane, Split, Tabbed, Stacked, StatusBar, CommandLine, List, Table, Reader, Spinner. Modules: tiles, core, layout, theme, widgets, data, app.
