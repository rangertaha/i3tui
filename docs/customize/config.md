# Config file

Apps that use the tiling module read an i3-style config file. Apps that don't can still read one for keys and themes. A kernel app's own TOML file, with each component's settings, is on [App config](app-config.md).

```rust,no_run
# use std::path::Path;
# use i3tui::tiles::Config;
# fn main() -> Result<(), String> {
# let home = Path::new("/home/you");
let config = Config::load_file(Path::new("/home/you/.config/myapp/config"), Some(home))?;
# drop(config);
# Ok(())
# }
```

```text
# keys
set $mod Alt
bindsym $mod+Return open terminal
bindsym $mod+q kill

# the look
theme tron
lines rounded
statusbars focused

# a Mac's own keys
os mac {
    option_as_alt on
}
```

## How it's read

A config is read in this order, and a later line wins over an earlier one for the same key or setting:

1. the built-in modes and the default config
2. your file, with its `include`s read in their place
3. the `setting` lines `:set` kept in it, read again
4. what you change while you work: keys bound with `:bind`, a script's keys

Each change reads all of them again from the start, so a key you bind while you work wins over your file, and a setting you `:set` wins over whatever your file sets, an `os` block too.

An `os nix {`, `os win {` or `os mac {` block holds lines for one system. The block for your system is read in its place, as if its lines were written there plainly. A key it binds over one bound above it is what the block is for, so it isn't listed as bound twice. Another system's block is only checked, so a line in it that doesn't read is still listed. The system is `os`, a setting of its own, set outside the blocks.

An `include` line reads other files in its place. A path is beside the including file unless it starts with `/` or `~`, and `*` or `?` in its last part matches every file there that fits, in name order. A file an include names outright must read, or the config doesn't load. A file a pattern matched that won't open, or a pattern that matches nothing, is left out and listed.

## A line that does not read

A config is read as i3 reads one. A line that does not read is left out and the rest of the config still loads. A config where no line reads gives you the defaults.

Lines that read and do nothing here, like i3's `exec` or `for_window`, and keys bound twice are kept too. When a config has any of these you get one notice, `3 config lines not used · config issues lists them`. `:config issues` lists each line with its number and why. Changing a setting with `:set` or a key with `:bind` keeps the list, and says nothing again.

## Keys

A key can be written several ways, and they all bind the same key: `$mod+Shift+1`, `$mod+!` and `$mod+exclam` are one key, and so are `H` and `Shift+h`. The [keys page](keys.md#how-a-key-is-written) has the rules.

A few keys can't be bound because no terminal sends them as written. `Ctrl+i`, `Ctrl+m` and `Ctrl+[` arrive as `Tab`, `Enter` and `Esc`, so a line that binds one is listed in `:config issues` and binds nothing. Bind `Tab`, `Enter` or `Esc` instead.

A keypad key reaches the app as the plain key it types: `KP_1` is `1`, `KP_Add` is `+`. A keypad line never takes a binding away from the plain key. When the plain key is bound already, the keypad line is listed with why and the plain key keeps its binding.

## Names, numbers and times

A name with a space, a `"`, a `\`, a `#` or a `'` in it is written in double quotes, with `\"` for a quote and `\\` for a backslash: `workspace 2 "mail #2"`, `rename workspace to "say \"hi\""`. i3tui writes a name back the same way whenever it writes a command or a config line.

A number is digits alone. `+5`, `-5`, `5.0` and ` 5` don't read, nor a number past what the setting takes.

A length of time is a number and a unit, `ms`, `s`, `m`, `h` or `d`, or several added: `90s`, `500ms`, `1.5h`, `1h30m`, `7d`. A number alone is seconds, unless the setting says otherwise (`timeoutlen 400` is milliseconds). The longest is 100 years. Times are written back the same way, days first: `1d1h`, `2m30s500ms`.

## :set

`:set NAME VALUE` changes a setting while you work and hands the app the line `setting NAME VALUE` to keep at the end of your config file. A `setting` line is read after everything else in the file, its `os` blocks too, so the value you set is the one in use on the next start as well.

`:set` refuses a value that would read back as something else from the config file: one with a newline or another control character, one ending in `\` (it would join the next line), and one naming a variable your config sets with `set $name`, since the file would put that variable's value there. Any other `$`, like a shell's `$HOME`, is kept as you typed it.

## i3 lines

An i3 config loads as it is. Each of i3's lines and commands is in one table, and is used whole, read and listed in `:config issues` with why, or refused with why. None is taken half. The whole table is in [i3 lines](../reference/i3.md).

These work as in i3: `default_orientation`, `workspace_layout`, `focus_wrapping` (`workspace` and `force` too, and the older `force_focus_wrapping`), `workspace number "1"` (and `workspace number "1: mail"`, read as workspace 1), `workspace next_on_output` and `prev_on_output` (a terminal has one screen), `move window to workspace`, `move left 20 px`, `resize grow width 10 px or 10 ppt` (`left`, `right`, `up` and `down` too), `kill window` and `kill client`, `fullscreen toggle global`, `nop` with a comment after it, `mode --pango_markup "NAME" {`, `set_from_resource $name RESOURCE FALLBACK` (the fallback is the value, a terminal has no X resources), and the key names `KP_Enter`, the other `KP_` keys, `Page_Up`, `Page_Down` and `F1` to `F35`.

Lines for what a terminal has no use for are read and listed with why: `exec`, `for_window`, `assign`, `font`, `floating_modifier`, `tiling_drag`, `focus_follows_mouse`, `mouse_warping`, `gaps`, the border lines, `focus_on_window_activation`, `popup_during_fullscreen`, `workspace N output` and `workspace N gaps`, the `client.` colours a pane has no part for, a bar's lines and its `colors` block, `set $mod Mod4` (`$mod` stays as it was), keys bound to `XF86` keys, mouse buttons or `Mod4`, and keys bound to `reload`, `restart`, the scratchpad, marks, criteria (`[class="x"] focus`), `floating enable` or `disable`, `fullscreen enable` or `disable`, `split toggle`, `layout toggle all` and any `layout toggle` but `layout toggle split`, `resize set`, `sticky`, `swap`, `border`, and `move container to workspace back_and_forth`, `next` or `prev`. A workspace named rather than numbered (`workspace mail`) is refused: a workspace here is its number.

## App settings

Each setting is a line of its own (`statusbars focused`), and `:set` changes it while you work. The [settings reference](../reference/settings.md) lists every one with its values and default, made from the code. Other lines of i3tui's own:

| line | does |
|---|---|
| `theme NAME` | the colours ([Theme](theme.md)) |
| `client.ROLE #rrggbb` | one colour of the theme, or `transparent` for the terminal's own |
| `client.title #rrggbb` | the headings' text, which follows `client.text` until you set it |
| `workspace N NAME` | names workspace N |
| `bin PATH` | a folder of programs, a line each: the picker's Programs tab lists every program in it, after those in the `bin/` beside the app, and `program NAME` runs one in a new pane. A relative path is the config file's folder's, `~` the home folder |
| `bin PATH sudo` | the same, its programs run as root: the picker asks for sudo's password in a password field when sudo wants it |
| `sudo NAME` | program `NAME` runs as root, through sudo, wherever it is. A program whose file is root's and that only root may run is run through sudo without one |
| `bar { position top }` | where the bar is |
| `timer { }` | the full-screen [Timer](../components/timer.md)'s defaults, a line each inside the braces: `duration`, `exec`, `unlock` |
| `os NAME { }` | lines for one system, see [How it's read](#how-it-s-read) |

## Layout by breakpoint

| line | does |
|---|---|
| `hide below BP` | hides the pane below a breakpoint |
| `layout L below BP` | uses layout `L` below a breakpoint ([Responsive tiling](../layout/responsive-tiling.md)) |

The tiling module's own settings and commands are listed in the reference, made from the code so they can't drift: [settings](../reference/settings.md) and [commands](../reference/commands.md).
