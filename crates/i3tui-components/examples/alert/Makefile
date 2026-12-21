# This component's examples, named after the folder. `make` lists them,
# `make WHICH` runs one, `make test` runs its tests, `make check` all of
# make component.

C := $(notdir $(CURDIR))
ROOT := ../../../..
EXAMPLES := $(basename $(wildcard *.rs))

.PHONY: list test check $(EXAMPLES)

list:
	@echo "make WHICH runs one of: $(EXAMPLES)"
	@echo "make test runs its tests, make check lints, tests and checks its pictures"

$(EXAMPLES):
	cd $(ROOT) && cargo run -q -p i3tui-components --example $(C)-$@

test:
	cd $(ROOT) && cargo test -q -p i3tui-components --all-features --test $(C)

check:
	$(MAKE) -C $(ROOT) component C=$(C)
