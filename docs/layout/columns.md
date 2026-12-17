# Columns

## Spans

```rust
Col::new(12)            // 12 of 12 at every width
Col::new(12).md(6)      // full below md, half from md
Col::new(12).md(6).lg(4)
Col::auto()             // as wide as its content
Col::fill()             // shares what's left with other fill columns
```

A span set for a breakpoint applies to the ones above it too, until another span overrides it.

## Offset

```rust
Col::new(4).offset_md(4)   // skips 4 columns from md up
```

## Order

```rust
Col::new(6).order_md(2)    // drawn and focused second from md up
```

Order changes where a column goes and where it sits in the Tab order. It doesn't change its state or its key.

## Alignment

```rust
Row::new().align(Align::Center)        // vertical, within a line
Row::new().justify(Justify::Between)   // horizontal, leftover space
```
