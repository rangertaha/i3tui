# System monitor

A dashboard for one machine: CPU and memory charts, usage bars, sparklines and a process table. It shows off the grid with breakpoints, Cards, live data feeds as hooks, and a big table that stays fast because it only draws the rows you can see.

## The screen

At 100 columns (md):

```text
 sysmon   atlas  up 12d 4h   [Overview]  Processes  Network  Disks              ? help   q quit     
────────────────────────────────────────────────────────────────────────────────────────────────────
┌─ CPU 37% ──────────────────────────────────────┐┌─ Memory 11.2 / 32 GiB ─────────────────────────┐
│ ▁▂▃▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇█▇▆▅▄▃▂▁▁▂ ││ █▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇█▇▆▅▄▃▂▁▁▂▃▅▇█▆ │
│ ▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇█▇▆▅▄▃▂▁▁▂▃▅▇ ││ ▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇█▇▆▅▄▃▂▁▁▂▃▅▇█▆▄▃▂▁ │
│ ▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇█▇▆▅▄▃▂▁▁▂▃▅▇█▆▄▃ ││ ▃▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇█▇▆▅▄▃▂▁▁▂▃▅ │
│ 0s                                        60s  ││ 0s                                        60s  │
│ core 1 41%  core 2 33%  core 3 52%  core 4 22% ││ used 11.2  cache 9.8  swap 0.0 GiB             │
│                                                ││                                                │
└────────────────────────────────────────────────┘└────────────────────────────────────────────────┘
┌─ Load ────────────────┐┌─ Disk / ──────────────┐┌─ Net in ──────────────┐┌─ Net out ─────────────┐
│ 1.24 0.98 0.77        ││ █████████░░░ 71%      ││ 2.4 MB/s              ││ 310 KB/s              │
│ ▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇ ││ 412 / 580 GiB         ││ ▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂ ││ ▂▃▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃ │
└───────────────────────┘└───────────────────────┘└───────────────────────┘└───────────────────────┘
┏━ Processes 312 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃   PID  USER    CPU%   MEM%  TIME      COMMAND                                                    ┃
┃ ▶ 4121 ranger  38.2    4.1  01:22:10  cargo build --release                                      ┃
┃   2210 ranger  12.0    2.3  00:41:02  nvim src/kernel.rs                                         ┃
┃   1984 root     4.4    0.9  12:01:44  Xorg :0                                                    ┃
┃    877 ranger   1.2    6.8  02:10:13  firefox                                                    ┃
┃   … 307 more, only visible rows are drawn                                                        ┃
┃                                                                                                  ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

At 60 columns (sm), Cards go two to a row and the table drops columns:

```text
 sysmon  atlas   [Overview]  Procs  Net    ≡ menu  ? help   
────────────────────────────────────────────────────────────
┌─ CPU 37% ──────────────────┐┌─ Mem 11.2 GiB ─────────────┐
│ ▁▂▃▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆ ││ █▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂ │
│ ▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂ ││ ▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆ │
│ ▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄ ││ ▃▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃ │
│                            ││                            │
└────────────────────────────┘└────────────────────────────┘
┌─ Load ─────────────────────┐┌─ Disk / ───────────────────┐
│ 1.24 0.98 0.77             ││ █████████░░░ 71%           │
│ ▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁ ││                            │
└────────────────────────────┘└────────────────────────────┘
┏━ Processes 312 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃   PID  CPU%  MEM%  COMMAND                               ┃
┃ ▶ 4121 38.2   4.1  cargo build --release                 ┃
┃   2210 12.0   2.3  nvim src/kernel.rs                    ┃
┃   1984  4.4   0.9  Xorg :0                               ┃
┃                                                          ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

At 40 columns (xs), one Card a row, and the small Cards move into the menu:

```text
 sysmon  atlas              ≡   ?       
────────────────────────────────────────
┌─ CPU 37% ────────────────────────────┐
│ ▁▂▃▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇ │
│ ▅▇█▆▄▃▂▁▂▄▆▇▆▅▃▂▁▂▃▅▆▇▆▄▃▂▁▂▃▄▅▆▇█▇▆ │
│                                      │
└──────────────────────────────────────┘
┌─ Mem 11.2 / 32 GiB ──────────────────┐
│ ███████░░░░░░░░░░░░░ 35%             │
│                                      │
└──────────────────────────────────────┘
┏━ Processes ━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃   CPU%  COMMAND                      ┃
┃ ▶ 38.2  cargo build --release        ┃
┃   12.0  nvim src/kernel.rs           ┃
┃    4.4  Xorg :0                      ┃
┃                                      ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 Load, Disk and Net are in ≡ menu       
```

At lg and up the four small Cards sit in a column beside the charts, and at xl the table gets its full set of columns (threads, I/O, start time).

## Container tree

```text
App
└── Container (fluid)
    ├── Navbar                          brand, tabs, menu below md
    ├── Row
    │   ├── Col(12).md(6) ── Card "CPU" ── Chart
    │   └── Col(12).md(6) ── Card "Memory" ── Chart | Progress below sm
    ├── Row                             .hidden_below(Sm), moves to menu
    │   ├── Col(6).md(3) ── Card "Load" ── Sparks
    │   ├── Col(6).md(3) ── Card "Disk /" ── Progress
    │   ├── Col(6).md(3) ── Card "Net in" ── Sparks
    │   └── Col(6).md(3) ── Card "Net out" ── Sparks
    └── Row
        └── Col(12) ── Card "Processes" ── Table (virtualized)
```

## Code sketch

```rust
use i3tui::prelude::*;

fn main() -> i3tui::Result<()> {
    App::builder()
        .root(component(sysmon, ()))
        .theme("i3tui")
        .run()
}

fn sysmon(cx: &mut Cx, _: &()) -> Element {
    // One feed for the whole app: sampled once a second on tokio,
    // handed to the UI as an event. Nothing here waits on it.
    let stats = cx.use_feed(SystemStats::every(Duration::from_secs(1)));
    let bp = cx.use_context::<Breakpoint>();
    let s = stats.latest();

    Container::fluid()
        .child(nav(bp))
        .child(
            Row::new()
                .child(Col::new(12).md(6).child(
                    Card::new().title(format!("CPU {:.0}%", s.cpu.total))
                        .child(Chart::line(&s.cpu.history).y_max(100.0)),
                ))
                .child(Col::new(12).md(6).child(memory_card(&s.mem, bp))),
        )
        .child(small_cards(&s).hidden_below(Sm))
        .child(Row::new().child(Col::new(12).child(component(processes, s.procs.clone()))))
        .into()
}

fn processes(cx: &mut Cx, procs: &Procs) -> Element {
    let sort = cx.use_state(|| SortBy::Cpu);
    let rows = cx.use_memo((procs.version(), sort.get()), || procs.sorted(sort.get()));
    cx.gauge("procs").set(rows.len() as f64);

    Card::new()
        .title(format!("Processes {}", rows.len()))
        .child(
            Table::new(rows)
                .column("PID", |p| p.pid.to_string()).min_width(Sm)
                .column("CPU%", |p| format!("{:.1}", p.cpu))
                .column("MEM%", |p| format!("{:.1}", p.mem)).hidden_below(Xs)
                .column("COMMAND", |p| p.cmd.clone()).fill()
                .on_key('s', move |_| sort.update(SortBy::next))
                .on_submit(|p| Modal::open(ProcDetail(p.pid))),
        )
        .into()
}
```

## Keys

| key | does |
|---|---|
| `Tab`, `Shift+Tab` | move between Cards |
| `j`, `k`, arrows | move in the table |
| `s` | change the sort column |
| `Enter` | show the process in a Modal |
| `K` | send a signal, after a confirm |
| `1` to `4` | switch tabs in the Navbar |
| `?` | keys for what has focus |
| `q` | quit |

## State and data

- The feed sits at the root. A sample is taken on tokio once a second and lands as an event, so only the Cards whose numbers changed re-render.
- Sort order is state in the processes component. Sorting runs in `use_memo`, keyed by the sample's version and the sort, so it only runs when one of them changes.
- History for the charts is a ring of 60 samples kept by the feed, not copied per frame.

## Speed

- The table draws only visible rows, so 300 or 30,000 processes cost the same per frame.
- A sample that changes nothing on screen doesn't mark anything dirty.
- Holding `j` coalesces into one move per frame.
- Idle between samples, the app uses no CPU.

## Uses

Navbar, Container, Row, Col, Card, Chart, Progress, Sparks, Table, Modal. Modules: layout, theme, widgets, data, app.
