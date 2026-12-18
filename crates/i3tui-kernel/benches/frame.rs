//! What a frame costs: a whole one, one after a change, a keyed reorder,
//! one with nothing to lay out again, a screen of drawing, and one for
//! each component the composition kit knows, by name.
//!
//! `make bench` runs them. `make perf-gate` holds the numbers that matter.

use criterion::measurement::WallTime;
use criterion::{BatchSize, BenchmarkGroup, Criterion, criterion_group, criterion_main};
use i3tui_kernel::testing::compose::{self, Catalog};
use i3tui_kernel::{Element, Kernel};

#[path = "../tests/support/bench.rs"]
mod bench;

use bench::{HEIGHT, WIDTH, bench_tree, change, full_screen, keyed, mount, reorder};

fn frames(c: &mut Criterion) {
    c.bench_function("full_frame_220x60_300", |b| {
        b.iter_batched(
            || mount(Kernel::new(), bench_tree(300)),
            |(mut kernel, view, mut buf)| kernel.frame(view, &mut buf),
            BatchSize::SmallInput,
        );
    });

    let (mut kernel, view, mut buf) = mount(Kernel::new(), bench_tree(300));
    kernel.frame(view, &mut buf);
    let mut value = 0;
    c.bench_function("one_change_220x60_300", |b| {
        b.iter(|| {
            value += 1;
            change(0, value);
            kernel.frame(view, &mut buf);
        });
    });
    c.bench_function("layout_cached_220x60_300", |b| {
        b.iter(|| kernel.frame(view, &mut buf));
    });

    let (mut kernel, view, mut buf) = mount(Kernel::new(), keyed(1000));
    kernel.frame(view, &mut buf);
    c.bench_function("reconcile_1000_keyed_reorder", |b| {
        b.iter(|| {
            reorder(7);
            kernel.frame(view, &mut buf);
        });
    });

    let (mut kernel, view, mut buf) = mount(Kernel::new(), full_screen());
    kernel.frame(view, &mut buf);
    c.bench_function("draw_220x60", |b| {
        b.iter(|| kernel.frame(view, &mut buf));
    });
}

/// The first frame of `element` in the composition kit's kernel, at the
/// bench's size, named `name`, so a slow component shows by name.
fn compose_bench(group: &mut BenchmarkGroup<'_, WallTime>, name: &str, element: &Element) {
    group.bench_function(name, |b| {
        b.iter_batched(
            || mount(compose::kernel(), element.clone()),
            |(mut kernel, view, mut buf)| kernel.frame(view, &mut buf),
            BatchSize::SmallInput,
        );
    });
}

fn components(c: &mut Criterion) {
    compose::quiet_planted_panics();
    let mut group = c.benchmark_group(format!("compose_{WIDTH}x{HEIGHT}"));
    for sample in Catalog::kernel().components() {
        compose_bench(&mut group, sample.name(), &sample.sample(1));
    }
    group.finish();
}

criterion_group!(benches, frames, components);
criterion_main!(benches);
