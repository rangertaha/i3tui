# Saving and restoring

A session can be saved and brought back later: the layout, each view's focus, and what each container chose to keep.

## What a container keeps

```rust
let scroll = cx.use_persisted("scroll", || 0usize);
```

`use_persisted` is `use_state` that's also written to the snapshot under its container's key path, and read back on restore. The value must be `Serialize + DeserializeOwned`. Plain `use_state` isn't saved.

## Snapshots

```rust
let snap: Snapshot = kernel.snapshot();      // serde, JSON by default
kernel.restore(&snap)?;                      // before the first frame
```

A snapshot holds:

- every view's viewport, focus and key mode
- every tiling container's tree, with its breakpoint overrides
- every shared container, by the name its component was registered under, and its props
- every `use_persisted` value, keyed by container path

Restoring a container whose component isn't registered any more leaves a placeholder that says so, and keeps its saved values for a later restore.

## Versions

Snapshots carry a version. A module can register a migration for its own saved values:

```rust
reg.migrate("tiling", 3, |old| upgrade_v2_to_v3(old));
```
