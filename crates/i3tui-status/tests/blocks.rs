//! The built-in blocks, each read from fixtures of /proc and /sys under
//! tests/fixtures, never from the system it runs on.
#![allow(clippy::unwrap_used, reason = "tests write as they like")]

use std::path::PathBuf;
use std::time::Duration;

use i3tui_num::Finite;
use i3tui_status::block::{Polled, Shown, Tone};
use i3tui_status::blocks::battery::{self, Battery, Status};
use i3tui_status::blocks::cpu::{self, Cpu, Ticks};
use i3tui_status::blocks::disk::{Disk, Space};
use i3tui_status::blocks::load::{self, Load};
use i3tui_status::blocks::memory::{self, Memory};
use i3tui_status::blocks::network::{self, Network};
use i3tui_status::blocks::temperature::{self, Temperature};
use i3tui_status::blocks::{Sys, block};
use i3tui_status::config::{BlockConfig, Kind};

fn root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn sys(name: &str) -> Sys {
    Sys::at(root(name))
}

fn fixture(name: &str, path: &str) -> String {
    std::fs::read_to_string(root(name).join(path)).unwrap()
}

fn texts(shown: &[Shown]) -> Vec<&str> {
    shown.iter().map(|s| s.text.as_str()).collect()
}

#[test]
fn cpu_reads_proc_stat_and_takes_the_difference() {
    let ticks = cpu::parse_stat(&fixture("laptop", "proc/stat")).unwrap();
    let idle = 46_828_483 + 16_683;
    let total = 10_132_153 + 290_696 + 3_084_719 + idle + 25_195;
    assert_eq!(
        ticks,
        Ticks {
            busy: total - idle,
            total
        }
    );
    assert_eq!(cpu::usage(None, ticks), Finite::from(22));
    let later = Ticks {
        busy: ticks.busy + 30,
        total: ticks.total + 40,
    };
    assert_eq!(cpu::usage(Some(ticks), later), Finite::from(75));
    assert_eq!(cpu::usage(Some(later), later), Finite::ZERO);
    assert_eq!(cpu::parse_stat("intr 1 2 3"), None);
    assert_eq!(cpu::parse_stat("cpu  a b c d"), None);

    let mut block = Cpu::new(&BlockConfig::of(Kind::Cpu), sys("laptop"));
    assert_eq!(texts(&block.read()), ["CPU 22%"]);
    // Read again with nothing changed: nothing was busy.
    assert_eq!(texts(&block.read()), ["CPU 0%"]);
}

#[test]
fn memory_reads_proc_meminfo() {
    let info = memory::parse_meminfo(&fixture("laptop", "proc/meminfo")).unwrap();
    assert_eq!(info.total, 16_303_428 * 1024);
    assert_eq!(info.available, 8_151_714 * 1024);
    // An old kernel's, with no MemAvailable: free, buffers and cached.
    let old = memory::parse_meminfo(&fixture("old", "proc/meminfo")).unwrap();
    assert_eq!(old.available, 300_000 * 1024);
    assert_eq!(memory::parse_meminfo("MemFree: 1 kB"), None);

    let mut config = BlockConfig::of(Kind::Memory);
    config.format = Some("{used}/{total} {percent}%".to_owned());
    let mut block = Memory::new(&config, sys("laptop"));
    let shown = block.read();
    assert_eq!(texts(&shown), ["7.8G/15.5G 50%"]);
    assert_eq!(shown[0].tone, Tone::Plain);
    let mut old = Memory::new(&BlockConfig::of(Kind::Memory), sys("old"));
    let shown = old.read();
    assert_eq!(texts(&shown), ["MEM 85%"]);
    assert_eq!(shown[0].tone, Tone::Warning);
}

#[test]
fn load_reads_proc_loadavg() {
    let loads = load::parse_loadavg(&fixture("laptop", "proc/loadavg")).unwrap();
    assert_eq!(loads.written, ["0.52", "0.58", "0.59"]);
    assert_eq!(loads.one, Finite::new(0.52).unwrap());
    assert_eq!(load::parse_loadavg("0.5 x 1"), None);
    assert_eq!(load::parse_loadavg("nan 1 1"), None);

    let mut config = BlockConfig::of(Kind::Load);
    config.format = Some("{one} {five} {fifteen}".to_owned());
    let mut block = Load::new(&config, sys("laptop"));
    assert_eq!(texts(&block.read()), ["0.52 0.58 0.59"]);
    config.warning = Finite::new(0.5);
    config.danger = Finite::new(0.6);
    let shown = Load::new(&config, sys("laptop")).read();
    assert_eq!(shown[0].tone, Tone::Warning);
}

#[test]
fn disk_counts_as_df_does() {
    // 4 KiB fragments: 1000 blocks, 300 free, 250 of them free to anyone.
    let space = Space::of(4096, 1000, 300, 250);
    assert_eq!(space.total, 4_096_000);
    // 700 used of the 950 that are used or could be: 74%.
    assert_eq!(space.used_percent(), Finite::from(74));
    let mut config = BlockConfig::of(Kind::Disk);
    config.path = Some("/home".to_owned());
    config.format = Some("{path} {free} {percent}%".to_owned());
    let disk = Disk::new(&config);
    let shown = disk.show(space);
    assert_eq!(shown.text, "/home 1000.0K 74%");
    assert_eq!(shown.tone, Tone::Plain);
    let full = disk.show(Space::of(4096, 1000, 10, 0));
    assert_eq!(full.tone, Tone::Danger);
    assert_eq!(Space::of(4096, 0, 0, 0).used_percent(), Finite::ZERO);
}

#[test]
fn network_reads_sys_class_net() {
    let laptop = sys("laptop");
    let eth = network::read_link(&laptop, "eth0").unwrap();
    assert!(eth.up);
    assert_eq!((eth.received, eth.sent), (123_456_789, 9_876_543));
    assert!(!network::read_link(&laptop, "wlan0").unwrap().up);
    assert_eq!(network::read_link(&laptop, "wwan0"), None);
    // The first that's up, loopback left out.
    assert_eq!(network::pick(&laptop), Some("eth0".to_owned()));
    // None up: the first anyway.
    assert_eq!(network::pick(&sys("old")), Some("eth0".to_owned()));
    assert_eq!(network::pick(&sys("empty")), None);

    assert_eq!(network::rate(1000, 3048, Duration::from_secs(2)), 1024);
    assert_eq!(network::rate(5000, 1000, Duration::from_secs(1)), 0);
    assert_eq!(network::rate(0, 1000, Duration::ZERO), 0);

    let block = Network::new(&BlockConfig::of(Kind::Network), laptop.clone());
    let shown = block.show("eth0", &eth, (2048, 512));
    assert_eq!(shown.text, "eth0 2.0K/s↓ 512B/s↑");
    let mut first = Network::new(&BlockConfig::of(Kind::Network), laptop.clone());
    assert_eq!(texts(&first.read()), ["eth0 0B/s↓ 0B/s↑"]);
    let mut config = BlockConfig::of(Kind::Network);
    config.interface = Some("wlan0".to_owned());
    let down = Network::new(&config, laptop.clone()).read();
    assert_eq!(texts(&down), ["wlan0 down"]);
    assert_eq!(down[0].tone, Tone::Danger);
    config.interface = Some("wwan0".to_owned());
    assert_eq!(Network::new(&config, laptop).read(), vec![]);
}

#[test]
fn battery_reads_sys_class_power_supply() {
    let laptop = sys("laptop");
    assert_eq!(battery::pick(&laptop), Some("BAT0".to_owned()));
    let charge = battery::read_charge(&laptop, "BAT0").unwrap();
    assert_eq!(charge.percent, 15);
    assert_eq!(charge.status, Status::Discharging);
    // 7.5 Wh at 5 W: an hour and a half.
    assert_eq!(charge.remaining, Some(Duration::from_mins(90)));
    assert_eq!(battery::clock(Duration::from_mins(90)), "1:30");

    let shown = Battery::new(&BlockConfig::of(Kind::Battery), laptop).read();
    assert_eq!(texts(&shown), ["BAT 15% 1:30"]);
    assert_eq!(shown[0].tone, Tone::Warning);
    assert!(!shown[0].urgent);

    // An old one: charge and current, no capacity, charging.
    let old = sys("old");
    let charge = battery::read_charge(&old, "BAT1").unwrap();
    assert_eq!(charge.percent, 75);
    assert_eq!(charge.status, Status::Charging);
    assert_eq!(charge.remaining, Some(Duration::from_mins(30)));
    let mut config = BlockConfig::of(Kind::Battery);
    config.format = Some("{status} {percent}%".to_owned());
    let shown = Battery::new(&config, old).read();
    assert_eq!(texts(&shown), ["charging 75%"]);
    assert_eq!(shown[0].tone, Tone::Good);
}

#[test]
fn a_low_battery_is_urgent_only_while_discharging() {
    let block = Battery::new(&BlockConfig::of(Kind::Battery), sys("empty"));
    let low = |status| battery::Charge {
        percent: 5,
        status,
        remaining: None,
    };
    let shown = block.show(&low(Status::Discharging));
    assert_eq!(shown.text, "BAT 5%");
    assert_eq!(shown.tone, Tone::Danger);
    assert!(shown.urgent);
    let plugged = block.show(&low(Status::Idle));
    assert_eq!(plugged.tone, Tone::Plain);
    assert!(!plugged.urgent);
}

#[test]
fn temperature_reads_thermal_or_hwmon() {
    assert_eq!(temperature::degrees("47500"), Some(48));
    assert_eq!(temperature::degrees("-1500"), Some(-2));
    assert_eq!(temperature::degrees("warm"), None);
    let laptop = sys("laptop");
    assert_eq!(
        temperature::source(&laptop, None, None).as_deref(),
        Some("/sys/class/thermal/thermal_zone0/temp")
    );
    assert_eq!(
        temperature::source(&sys("old"), None, None).as_deref(),
        Some("/sys/class/hwmon/hwmon0/temp1_input")
    );
    assert_eq!(temperature::source(&sys("empty"), None, None), None);

    let shown = Temperature::new(&BlockConfig::of(Kind::Temperature), laptop).read();
    assert_eq!(texts(&shown), ["48°C"]);
    assert_eq!(shown[0].tone, Tone::Plain);
    let hot = Temperature::new(&BlockConfig::of(Kind::Temperature), sys("old")).read();
    assert_eq!(hot[0].tone, Tone::Danger);
}

#[test]
fn a_block_whose_source_is_missing_shows_nothing() {
    let empty = sys("empty");
    let mut config = BlockConfig::of(Kind::Cpu);
    assert_eq!(Cpu::new(&config, empty.clone()).read(), vec![]);
    config.kind = Kind::Memory;
    assert_eq!(Memory::new(&config, empty.clone()).read(), vec![]);
    config.kind = Kind::Load;
    assert_eq!(Load::new(&config, empty.clone()).read(), vec![]);
    config.kind = Kind::Network;
    assert_eq!(Network::new(&config, empty.clone()).read(), vec![]);
    config.kind = Kind::Battery;
    assert_eq!(Battery::new(&config, empty.clone()).read(), vec![]);
    config.kind = Kind::Temperature;
    assert_eq!(Temperature::new(&config, empty).read(), vec![]);
    config.kind = Kind::Disk;
    config.path = Some("/nonexistent/mount".to_owned());
    assert_eq!(Disk::new(&config).read(), vec![]);
}

#[test]
fn short_formats_and_thresholds_come_from_the_config() {
    let mut config = BlockConfig::of(Kind::Temperature);
    config.format = Some("temp {temp}".to_owned());
    config.short_format = Some("{temp}".to_owned());
    config.warning = Finite::new(40.0);
    config.danger = Finite::new(60.0);
    let shown = Temperature::new(&config, sys("laptop")).read();
    assert_eq!(shown[0].text, "temp 48");
    assert_eq!(shown[0].short.as_deref(), Some("48"));
    assert_eq!(shown[0].tone, Tone::Warning);
    // Every built-in kind makes a block.
    let env = i3tui_status::blocks::Env {
        sys: sys("laptop"),
        runtime: i3tui_runtime::Runtime::new(),
    };
    for kind in [
        Kind::Time,
        Kind::Cpu,
        Kind::Memory,
        Kind::Disk,
        Kind::Load,
        Kind::Network,
        Kind::Battery,
        Kind::Temperature,
    ] {
        assert!(block(&BlockConfig::of(kind), &env).is_ok(), "{kind:?}");
    }
}
