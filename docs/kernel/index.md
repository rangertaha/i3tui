# Kernel

The kernel is `i3tui-kernel`. It holds a tree of containers and does six things with it: render, lay out, draw, route events, schedule frames and load modules. Everything else is a module.

Its whole public API fits on these pages. If a feature can be a module, it isn't in the kernel.

```{toctree}
:maxdepth: 1

containers
composition
hooks
context
events-and-focus
keys
layout-protocol
modules-and-bus
views
persistence
large-data
instrumentation
intent
testing
```
