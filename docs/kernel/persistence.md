# Saving and restoring

A session can be saved and brought back later: the layout, each view's focus, and what each container chose to keep.

## What a container keeps

```rust
let scroll = cx.use_persisted("scroll", || 0usize);
```

`use_persisted` is `use_state` that's also written to the snapshot under its container's path and the name you give it, and read back on the container's first render after a restore. If that render fails before it gets there, the value waits for the next one. The value must be `Serialize + DeserializeOwned`. Plain `use_state` isn't saved. Use each name once per container.

A saved value that doesn't read back as the type asked for is dropped, and `init` makes a fresh one. Nothing fails.

## Snapshots

```rust
let snap: Snapshot = kernel.snapshot();
let json = serde_json::to_string(&snap)?;

// Next start: modules, then the same views in the same order, then restore.
let snap: Snapshot = serde_json::from_str(&json)?;
kernel.restore(&snap)?;                      // before the first frame
```

`Snapshot` is plain serde, JSON is just the format these docs use. A snapshot holds:

- every view, in the order it was added: its viewport, focus path and key mode, and what its containers kept
- every shared container opened with `registered(name, props)`, by its id, name and props
- what shared containers kept, under their `shared/Name#id` paths
- each module's own data, with its version

Restore gives each saved view to the view added at the same place. A view the snapshot doesn't have starts fresh. A saved view with no view to go to is written into the next snapshot as it was, after the live views, so its focus and values wait for a later restore. Focus comes back after the first render, if that path is still there and can take focus.

Shared containers come back with the same ids, so a `SharedId` a container kept with `use_persisted` still places the same one. Only those opened with `registered` are opened again, the host spawns the rest itself. A restored one whose component isn't registered any more shows a placeholder that says so.

Kept values whose path isn't there after a restore aren't lost. They're written into the next snapshot as they were, for a later restore.

`restore` refuses a snapshot after the first frame (`RestoreError::AfterFirstFrame`), one from a newer kernel (`Version`), a shared container whose id was given to one spawned before the restore, still open or not (`SharedTaken`), an id past `MAX_SHARED_ID` (`SharedIdOutOfRange`), and the same id twice (`DuplicateShared`). When it refuses, nothing changed.

## Module data and versions

A module keeps its own data with `kernel.set_module_data(name, value)` and reads it back with `kernel.module_data(name)`. Data starts at version 1. A module registers a migration for each version after that:

```rust
reg.migrate("tiling", 2, |old| upgrade_v1_to_v2(old));
reg.migrate("tiling", 3, |old| upgrade_v2_to_v3(old));
```

On restore, the migrations newer than the saved data run oldest first, whatever order they were registered in. New data is saved at the newest version.
