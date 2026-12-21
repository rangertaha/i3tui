# This component's examples, named after the folder. `make` shows a menu
# of them to run one after another, `make WHICH` runs one, `make list`
# lists them, `make test` runs its tests, `make check` all of make
# component.

C := $(notdir $(CURDIR))
ROOT := ../../../..
EXAMPLES := $(basename $(wildcard *.rs))
SHELL := bash

.PHONY: menu list test check $(EXAMPLES)

menu:
	@cd $(ROOT) && cargo build -q -p i3tui-components $(addprefix --example $(C)-,$(EXAMPLES))
	@names=($(EXAMPLES)); \
	while true; do \
		echo; echo "$(C) examples:"; \
		for i in "$${!names[@]}"; do echo "  $$((i + 1))) $${names[$$i]}"; done; \
		read -r -p "run which (number or name, Enter quits)? " pick || break; \
		[ -z "$$pick" ] && break; \
		if [[ "$$pick" =~ ^[0-9]+$$ ]] && [ "$$pick" -ge 1 ] && [ "$$pick" -le $${#names[@]} ]; then \
			pick=$${names[$$((pick - 1))]}; \
		fi; \
		if [[ " $${names[*]} " == *" $$pick "* ]]; then \
			(cd $(ROOT) && cargo run -q -p i3tui-components --example $(C)-$$pick); \
		else echo "no example $$pick"; fi; \
	done

list:
	@echo "make WHICH runs one of: $(EXAMPLES)"
	@echo "make test runs its tests, make check lints, tests and checks its pictures"

$(EXAMPLES):
	cd $(ROOT) && cargo run -q -p i3tui-components --example $(C)-$@

test:
	cd $(ROOT) && cargo test -q -p i3tui-components --all-features --test $(C)

check:
	$(MAKE) -C $(ROOT) component C=$(C)
