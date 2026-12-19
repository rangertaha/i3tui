# Notifications

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

The notification centre. Every toast and alert that went by is kept here, grouped by where it came from, newest first, so a message you missed isn't gone. It opens from the bar, where the unread count sits as a badge, or with `$mod+n`.

## Example

![Notifications drawn in the i3tui theme](../img/components/notifications.svg)

```text
 sysmon    Overview                            alerts  U:5   $mod+n     
  PID   NAME     NOTIFICATIONS   U:5                         by source  
  412   i3tui    BUILD  2 unread                                   ▾    
  518   sshd      ● ERROR   12:04  Build failed on main                 
  733   postgres  ● WARNING 11:52  Tests took 4m, the usual is 2m       
  901   nginx       DONE    11:20  Pushed main to origin                
  1022  cron     DEPLOY  1 unread                                  ▾    
  1187  rsyslogd  ● INFO    11:58  Rollout waits for approval           
  1204  node        DONE    10:41  Deployed 1.4.2 to staging            
  1311  redis    PRICES  1 unread                                  ▾    
  1402  containe  ● WARNING 11:47  TSLA down 3%                         
  1480  dockerd  DISK  1 unread                                    ▾    
  1533  fail2ban  ● ERROR   09:15  /var is 94% full                     
  1601  chronyd  BACKUP  muted, 1 held back                        ▸    
  1688  dbus-dae  5 unread  8 kept                                      
  1702  systemd-logind 0.0%   3M     running                            
  1760  agetty          0.0%   1M     sleeping                          
```

```rust,compile_fail
app.module(Notifications::new().keep(500))

let unread = cx.use_context::<Notifications>().unread();
Navbar::new().end(Badge::count(unread).letter('U'))
```

```rust,compile_fail
toasts.push(Toast::new("Build failed on main").variant(Variant::Danger).source("build"));
```

## Parts

It's a Tron panel, a dark fill with a thin glowing edge, over the app. What's behind it is dimmed.

- **The title**: `NOTIFICATIONS` in the glow colour, the unread count as a badge, ` U:5 `, and at the right how the list is arranged, `by source`.
- **Group headers**: a source's name in capitals, muted, and how many of its notifications are unread. `▾` means it's open and `▸` that it's folded. A muted source says so on its header, `muted, 1 held back`.
- **Notifications**: one row each. A `●` in front means unread, and unread rows are bold. Then the level as a word, `ERROR`, `WARNING`, `INFO` or `DONE`, in its colour, the time, and the message. The row you're on glows.
- **The bar** at the bottom, shaded: how many are unread and how many are kept, and from `Md` up the keys.
- **No border**: with `.border(Border::None)` the centre's name goes to its parent's top line or its bar, and focus shows by the glow on the notification you're on, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

Groups are ordered by their newest notification, and each group's rows run newest first. Today's rows show the time, `12:04`, older ones the day, `17 Dec`. A message too long for the panel is cut with `…`, and the whole of it shows in the detail ([Responsive](#responsive)).

## Where they come from

Anything that tells you something goes in:

- **Toasts and alerts**: every [Toast](toast.md) and [Alert](alert.md) that appears is also kept here, when the centre is installed. A toast that times out of the corner stays in the list. `.source(name)` on either says where it came from, `app` when you don't.
- **Streams**: a table's alerts, a log's matches, a process's lines. Each carries its source's name.
- **Scripts**: `notify(...)` in Rune, or lines of JSON ([Streaming in and out](#streaming-in-and-out)).

Level words are the same everywhere: `ERROR`, `WARNING`, `INFO`, `DONE`. A kept notification keeps its context too, if it had one: a price alert carries the instrument, a failed build carries the build.

The centre keeps the newest 500 by default and drops the oldest read ones first, then the oldest. `.persist("notifications.jsonl")` keeps them across runs in a file.

## Reading them

Moving onto a row doesn't read it. `r` marks the row read, or unread again, and on a group header it does the whole group. `R` marks everything read. The unread count in the title and on the bar's badge follows at once. `Space` folds and unfolds a group.

`t` flips between the groups and one list by time. In the list by time each row also says its source:

![notifications flat](../img/components/notifications-flat.svg)

<!-- svg: notifications-flat -->
```text
 sysmon    Overview                            alerts  U:5   $mod+n     
  PID   NAME     NOTIFICATIONS   U:5                           by time  
  412   i3tui     ● ERROR   12:04  build   Build failed on main         
  518   sshd      ● INFO    11:58  deploy  Rollout waits for approval   
  733   postgres  ● WARNING 11:52  build   Tests took 4m, the usual i…  
  901   nginx     ● WARNING 11:47  prices  TSLA down 3%                 
  1022  cron        DONE    11:20  build   Pushed main to origin        
  1187  rsyslogd    DONE    10:41  deploy  Deployed 1.4.2 to staging    
  1204  node      ● ERROR   09:15  disk    /var is 94% full             
  1311  redis                                                           
  1402  containe                                                        
  1480  dockerd                                                         
  1533  fail2ban                                                        
  1601  chronyd                                                         
  1688  dbus-dae  5 unread  8 kept, 1 muted held back                   
  1702  systemd-logind 0.0%   3M     running                            
  1760  agetty          0.0%   1M     sleeping                          
```

## Clearing

`x` clears the row, or the whole group from its header. `X` clears everything, after a line on the bar asks `Clear 8 notifications?  y n`. Cleared notifications are gone, so an unread one asks the same question.

## Muting a source

`m` on a row or a header mutes its source. A menu asks for how long: an hour, until tomorrow, or for good.

![notifications mute](../img/components/notifications-mute.svg)

<!-- svg: notifications-mute -->
```text
 sysmon    Overview                            alerts  U:5   $mod+n     
  PID   NAME     NOTIFICATIONS   U:5                         by source  
  412   i3tui    BUILD  2 unread                                   ▾    
  518   sshd      ● ERROR   12:04  Build failed on main                 
  733   postgres  ● WARNING 11:52  Tests took 4m, the usual is 2m       
  901   nginx       DONE    11:20  Pushed main to origin                
  1022  cron     DEPLOY  1 unread                                  ▾    
  1187  rsyslogd  ● INFO    11:58  Rollout waits for approval           
  1204  node        DONE    10:41  Deployed 1.4.2 to staging            
  1311  redis    PRICES  1 unread                                  ▾    
  1402  containe  ● WARNING 11:47  TSLA down 3%                         
  1480  dockerd  DISK  1 unread                 MUTE DISK               
  1533  fail2ban  ● ERROR   09:15  /var is 94%  1 hour                  
  1601  chronyd  BACKUP  muted, 1 held back     until tomorrow          
  1688  dbus-dae                                for good                
  1702  systemd-                                                        
  1760  agetty    5 unread  8 kept                                      
  1812  bash                                                            
  1901  top             0.3%   3M     running                           
```

A muted source is still kept, so nothing is lost, but it stops popping toasts and stops counting in the badge. Its group stays at the bottom with `muted` on its header, and a number of how many it held back. `u` on the header unmutes it. Muted rows are hidden in the list by time unless you press `M`. A mute for an hour or until tomorrow ends by itself and says so in a toast.

## Finding

`/` searches the messages, and the sources too. The list shrinks to the notifications that match and the letters that matched are orange. Groups with no match go. Muted sources are searched as well, so a message you silenced is still findable.

![notifications search](../img/components/notifications-search.svg)

<!-- svg: notifications-search -->
```text
 sysmon    Overview                            alerts  U:5   $mod+n     
  PID   NAME     NOTIFICATIONS   U:5                                    
  412   i3tui     / fail                                   2 matches    
  518   sshd                                                            
  733   postgres BUILD  1 of 3 match                               ▾    
  901   nginx     ● ERROR   12:04  Build failed on main                 
  1022  cron                                                            
  1187  rsyslogd BACKUP  muted, 1 of 1                             ▾    
  1204  node        ERROR   02:00  Backup failed, the disk was full     
  1311  redis                                                           
  1402  containe                                                        
  1480  dockerd                                                         
  1533  fail2ban                                                        
  1601  chronyd                                                         
  1688  dbus-dae  2 of 8 shown              Esc clear  n next  N last   
  1702  systemd-logind 0.0%   3M     running                            
  1760  agetty          0.0%   1M     sleeping                          
```

`n` and `N` go to the next and last match, and `Esc` clears the search. While you type in the field, keys are characters. `:` opens the command line with its commands first: `notifications clear`, `notifications read`, `notifications mute disk 1h`, `notifications unmute disk`.

## Context

A notification can carry an FDC3 context, and picking it with `Enter` or a double click sends it out on the centre's channel ([FDC3](../fdc3/index.md)). `TSLA down 3%` carries the instrument, so a table on the channel jumps to TSLA. `Build failed on main` carries the build, so a pipeline view opens it. A notification with no context sends nothing and `Enter` only opens it. A context arriving on the channel moves the cursor to the newest notification that has the same context, and opens its group if it was folded.

```rust,compile_fail
Toast::new("TSLA down 3%")
    .variant(Variant::Warning)
    .source("prices")
    .context(json!({"type": "fdc3.instrument", "id": {"ticker": "TSLA"}}))
```

## Streaming in and out

Notifications are made for a stream. They come in from a source, one JSON line each, and what you do with them goes back out.

```rust,compile_fail
Notifications::new().json_lines(child.stdout.take().unwrap())     // a process, a socket, stdin
Notifications::new().events_to(logger_stdin)                       // what you do, as JSON lines
Notifications::new().expose("alerts")                              // for scripts outside the app
```

```json
{"notify": {"level": "warn", "source": "prices", "text": "TSLA down 3%", "context": {"type": "fdc3.instrument", "id": {"ticker": "TSLA"}}}}
{"notify": {"level": "error", "source": "build", "text": "Build failed on main"}}
{"clear": "build"}
```

Levels are `error`, `warn`, `info` and `done`. A line that doesn't read is skipped and counted. What people do goes out the same way:

```json
{"event": "read", "id": "n-412", "state": true}
{"event": "muted", "source": "disk", "until": "2026-12-19T09:00:00Z"}
{"event": "pick", "id": "n-409", "context": {"type": "fdc3.instrument"}}
```

A script outside the app uses `i3tui stream --send alerts feed` and `i3tui stream alerts events`. In [Rune](../rune/index.md), `notify(#{ level: "warn", source: "disk", text: "/var is 94% full" })`, and `notifications.on("NotificationPicked", |e| ...)`. Changes are applied once a frame, and events are only built when something listens.

## Variants

It takes no variant. Each notification takes its colour and word from its level.

| level | word | use it for |
|---|---|---|
| `Level::Error` | `ERROR` | failed, refused, down |
| `Level::Warning` | `WARNING` | needs a look |
| `Level::Info` | `INFO` | for your information |
| `Level::Done` | `DONE` | finished, saved, healthy |

## Moving

The centre floats, so it can be dragged by its title with the left mouse button, or moved with `$mod+Shift+hjkl` while it's focused. It opens at its anchor again next time, unless you give it `.remember_position(true)`. See [Floating](../layout/floating.md#moving).

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Notifications::new()` | |  | the centre; install it with `app.module(...)` |
| `.keep(n)` | `usize` | `500` | how many to keep |
| `.persist(path)` | `impl AsRef<Path>` | none | keep them across runs in a JSON lines file |
| `.group(g)` | `Group` | `Source` | `Source`, or `None` for one list by time |
| `.toggle_key(k)` | `Key` | `$mod+n` | opens and closes it |
| `.mute_for(d)` | `Duration` | `1 h` | what the first choice in the mute menu is |
| `Notifications::badge()` | | | a `Badge` of the unread count, `U:5`, for a bar |
| `.draggable(b)` | `bool` | `true` | can be moved with the mouse or `$mod+Shift+hjkl` |
| `.json_lines(r)` / `.source(s)` | `AsyncRead` / `Source` | none | notifications from a stream |
| `.events_to(w)` | `impl AsyncWrite` | none | the events as JSON lines |
| `.expose(name)` | `&str` | none | lets programs outside the app feed it and read its events through the control socket |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel contexts go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the context on pick, on every select, or never |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The panel is at most 64 cells wide, at the right under the bar. Below `Md` it takes the full width. At `Lg` there's room for a second panel beside it with the selected notification in full. Keys show on the bar from `Md`.

`Xs`, 36 columns: the panel fills the screen under the bar, and messages are cut with `…`.

![notifications xs](../img/components/notifications-xs.svg)

<!-- svg: notifications-xs -->
```text
 sysmon               alerts  U:5   
 NOTIFICATIONS   U:5                
 BUILD  2 unread                ▾   
  ● ERROR   12:04  Build failed on… 
  ● WARNING 11:52  Tests took 4m, … 
    DONE    11:20  Pushed main to … 
 DEPLOY  1 unread               ▾   
  ● INFO    11:58  Rollout waits f… 
    DONE    10:41  Deployed 1.4.2 … 
 PRICES  1 unread               ▾   
  ● WARNING 11:47  TSLA down 3%     
 DISK  1 unread                 ▾   
  ● ERROR   09:15  /var is 94% full 
 BACKUP  muted, 1 held back     ▸   
  5 unread  8 kept                  
  1702  systemd-logind 0.0%   3M    
```

`Sm`, 60 columns: the same width, with room for the whole of most messages.

![notifications sm](../img/components/notifications-sm.svg)

<!-- svg: notifications-sm -->
```text
 sysmon                                alerts  U:5   $mod+n 
 NOTIFICATIONS   U:5                              by source 
 BUILD  2 unread                                        ▾   
  ● ERROR   12:04  Build failed on main                     
  ● WARNING 11:52  Tests took 4m, the usual is 2m           
    DONE    11:20  Pushed main to origin                    
 DEPLOY  1 unread                                       ▾   
  ● INFO    11:58  Rollout waits for approval               
    DONE    10:41  Deployed 1.4.2 to staging                
 PRICES  1 unread                                       ▾   
  ● WARNING 11:47  TSLA down 3%                             
 DISK  1 unread                                         ▾   
  ● ERROR   09:15  /var is 94% full                         
 BACKUP  muted, 1 held back                             ▸   
  5 unread  8 kept                                          
  1702  systemd-logind 0.0%   3M     running                
```

`Md`, 100 columns: the panel is 64 wide at the right, the app stays visible beside it, and the keys come back on the bar.

![notifications md](../img/components/notifications-md.svg)

<!-- svg: notifications-md -->
```text
 sysmon                                                                        alerts  U:5   $mod+n 
  PID   NAME            CPU    MEM   NOTIFICATIONS   U:5                                 by source  
  412   i3tui           3.1%   42M   BUILD  2 unread                                           ▾    
  518   sshd            0.0%   6M     ● ERROR   12:04  Build failed on main                         
  733   postgres        1.8%   310M   ● WARNING 11:52  Tests took 4m, the usual is 2m               
  901   nginx           0.4%   18M      DONE    11:20  Pushed main to origin                        
  1022  cron            0.0%   2M    DEPLOY  1 unread                                          ▾    
  1187  rsyslogd        0.1%   5M     ● INFO    11:58  Rollout waits for approval                   
  1204  node            6.2%   188M     DONE    10:41  Deployed 1.4.2 to staging                    
  1311  redis           0.9%   30M   PRICES  1 unread                                          ▾    
  1402  containerd      0.3%   72M    ● WARNING 11:47  TSLA down 3%                                 
  1480  dockerd         0.5%   94M   DISK  1 unread                                            ▾    
  1533  fail2ban        0.0%   21M    ● ERROR   09:15  /var is 94% full                             
  1601  chronyd         0.0%   3M    BACKUP  muted, 1 held back                                ▸    
  1688  dbus-daemon     0.0%   2M     5 unread  8 kept                         hjkl ⏎ r R x m / t   
  1702  systemd-logind 0.0%   3M                                                                    
  1760  agetty          0.0%   1M     sleeping                                                      
```

`Lg`, 140 columns: a second panel shows the selected notification in full, with its context and the things you can do with it, as buttons.

![notifications lg](../img/components/notifications-lg.svg)

<!-- svg: notifications-lg -->
```text
 sysmon                                                                                                                alerts  U:5   $mod+n 
  PID   NAME   NOTIFICATIONS   U:5                                   by source    Build failed on main                                      
  412   i3tui  BUILD  2 unread                                             ▾      ERROR  Fri 18 Dec  12:04  build                           
  518   sshd    ● ERROR   12:04  Build failed on main                                                                                       
  733   postgr  ● WARNING 11:52  Tests took 4m, the usual is 2m                   The ci / test job failed on main at 3e4f2a1.              
  901   nginx     DONE    11:20  Pushed main to origin                            2 tests failed: history::search, table::sort.             
  1022  cron   DEPLOY  1 unread                                            ▾      The log is in /var/ci/3e4f2a1.log.                        
  1187  rsyslo  ● INFO    11:58  Rollout waits for approval                                                                                 
  1204  node      DONE    10:41  Deployed 1.4.2 to staging                        CONTEXT                                                   
  1311  redis  PRICES  1 unread                                            ▾      acme.build  main@3e4f2a1                                  
  1402  contai  ● WARNING 11:47  TSLA down 3%                                     Enter sends it on the app's channel.                      
  1480  docker DISK  1 unread                                              ▾                                                                
  1533  fail2b  ● ERROR   09:15  /var is 94% full                                  Open build   Read   Clear   Mute build                   
  1601  chrony BACKUP  muted, 1 held back                                  ▸                                                                
  1688  dbus-d                                                                                                                              
  1702  system  5 unread  8 kept                           hjkl ⏎ r R x m / t     build  1 of 3  unread                                     
  1760  agetty                                                                                                                              
  1812  bash            0.0%   4M     sleeping                                                                                              
```

### Tall and narrow

A tall `Xs` screen shows more groups open at once. Past what fits the panel scrolls, with a thumb in a scrollbar inside its right edge.

![notifications tall xs](../img/components/notifications-tall-xs.svg)

<!-- svg: notifications-tall-xs -->
```text
 sysmon               alerts  U:5   
 NOTIFICATIONS   U:5                
 BUILD  2 unread                ▾   
  ● ERROR   12:04  Build failed on… 
  ● WARNING 11:52  Tests took 4m, … 
    DONE    11:20  Pushed main to … 
 DEPLOY  1 unread               ▾   
  ● INFO    11:58  Rollout waits f… 
    DONE    10:41  Deployed 1.4.2 … 
 PRICES  1 unread               ▾   
  ● WARNING 11:47  TSLA down 3%     
 MAIL  1 unread                 ▾   
  ● INFO    11:30  3 new messages   
    DONE    09:02  Synced 14 folde… 
 DISK  1 unread                 ▾   
  ● ERROR   09:15  /var is 94% full 
    WARNING 08:40  Swap is in use   
 BACKUP  muted, 1 held back     ▸   
                                    
                                    
                                    
                                    
                                    
                                    
                                    
                                    
  5 unread  11 kept                 
  1311  redis           0.9%   30M  
```

## With other components

In a [Navbar](navbar.md), the centre hangs from its alerts count, which is a [Badge](badge.md). The same count, `U:5`, shows in the bar when the centre is closed.

![notifications with navbar](../img/components/notifications-with-navbar-md.svg)

<!-- svg: notifications-with-navbar-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon    Overview   Processes  Disks                                     alerts  U:5   $mod+n   │
│   PID   NAME            CPU    MEM NOTIFICATIONS   U:5                                by source  │
│   412   i3tui           3.1%   42M BUILD  2 unread                                          ▾    │
│   518   sshd            0.0%   6M   ● ERROR   12:04  Build failed on main                        │
│   733   postgres        1.8%   310  ● WARNING 11:52  Tests took 4m, the usual is 2m              │
│   901   nginx           0.4%   18M    DONE    11:20  Pushed main to origin                       │
│   1022  cron            0.0%   2M  DEPLOY  1 unread                                         ▾    │
│   1187  rsyslogd        0.1%   5M   ● INFO    11:58  Rollout waits for approval                  │
│   1204  node            6.2%   188    DONE    10:41  Deployed 1.4.2 to staging                   │
│   1311  redis           0.9%   30M PRICES  1 unread                                         ▾    │
│   1402  containerd      0.3%   72M  ● WARNING 11:47  TSLA down 3%                                │
│   1480  dockerd         0.5%   94M DISK  1 unread                                           ▾    │
│   1533  fail2ban        0.0%   21M  ● ERROR   09:15  /var is 94% full                            │
│   1601  chronyd         0.0%   3M  BACKUP  muted, 1 held back                               ▸    │
│   1688  dbus-daemon     0.0%   2M                                                                │
│   1702  systemd-logind 0.0%   3M    5 unread  8 kept                        hjkl ⏎ r R x m / t   │
│   1760  agetty          0.0%   1M                                                                │
│   1812  bash            0.0%   4M     sleeping                                                   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

When it's closed, a new notification still comes as a [Toast](toast.md) and the badge goes up, `U:5` to `U:6`. The toast goes away by itself and the notification stays.

![notifications with toast](../img/components/notifications-with-toast-sm.svg)

<!-- svg: notifications-with-toast-sm -->
```text
 sysmon    Overview                alerts  U:6   $mod+n     
  PID   NAME            CPU    MEM    STATE                 
  412   i3tui           3.1%   42M    running               
  518   sshd            0.0%   6M     sleeping              
  733   postgres        1.8%   310M   running               
  901   nginx           0.4%   18M    running               
  1022  cron            0.0%   2M     sleeping              
  1187  rsyslogd        0.1%   5M     sleeping              
  1204  node            6.2%   188M   running               
  1311  redis           0.9%   30M    running               
  1402  containerd      0.3%   72M    running               
  1480  dockerd         ERROR  Build failed on main         
  1533  fail2ban        0.0%   21M    sleeping              
  1601  chronyd         0.0%   3M     sleeping              
```

## Keys

| keys | does |
|---|---|
| `$mod+n` | open or close the centre |
| `h j k l`, arrows | move |
| `g g`, `G`, `Ctrl+d`, `Ctrl+u` | the first row, the last, half a page down, up |
| `Space` | fold or unfold a group |
| `Enter` | pick: send its context, and open it in the detail |
| `r`, `R` | mark the row or group read or unread; mark everything read |
| `x`, `X` | clear the row or group; clear everything, after asking |
| `m`, `u`, `M` | mute the source; unmute it; show or hide muted rows |
| `t` | groups, or one list by time |
| `/`, `n`, `N` | search, the next and last match |
| `:` | the command line |
| `$mod+Shift+h/j/k/l` | move the panel |
| `Esc` | close the centre, or leave a search |

## Mouse

Click the badge on the bar to open or close it. Click a row to move to it, a double click to pick it, and a click on a group header to fold it. Right-click a row for its menu: read, clear, mute. Drag the title to move the panel. The wheel scrolls.

## Events

| event | carries | when |
|---|---|---|
| `Notified` | `level`, `source`, `text`, `context` | a toast, an alert, a stream or a script raised a notification; the centre listens for it |
| `NotificationSelected` | `id`, `source`, `context` | the cursor moved to a row; coalesced to one a frame |
| `NotificationPicked` | `id`, `source`, `context` | `Enter` or a double click |
| `NotificationsRead` | `ids`, `state` | rows marked read or unread |
| `NotificationsCleared` | `ids` | rows cleared |
| `SourceMuted` | `source`, `until` | a source muted or unmuted |

Like every component's events, they go up the tree and to the bus, and they're only built when something listens. `Notified` is the one everything else sends, so with the centre not installed it costs nothing. A notification picked with a context broadcasts it on the centre's FDC3 channel.

## Accessibility

No meaning rests on colour alone. The level is a word, `ERROR` or `DONE`, unread is the `●` and bold text as well as the count, a muted source says `muted`, and the row you're on is a glowing band. A screen reader gets each row as text: `ERROR, 12:04, build, Build failed on main, unread`. The badge says `5 unread notifications`. With `NO_COLOR` the row you're on is reversed.

## Limits

500 notifications kept by default (`.keep(n)`), 64 sources, and 1,024 characters of a message.

## Made from

New in i3tui, built on [Toast](toast.md), [Alert](alert.md) and [Floating](../layout/floating.md).
