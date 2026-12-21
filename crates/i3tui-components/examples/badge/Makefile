# One component's examples, named after the folder.
#
# Self-documenting: every target has a `## description` comment and `##@`
# lines start a section. Run `make help` to list them; plain `make` shows
# a menu of the examples to run one after another.

C        := $(notdir $(CURDIR))
ROOT     := ../../../..
EXAMPLES := $(basename $(wildcard *.rs))
SHELL    := bash

.DEFAULT_GOAL := menu
.PHONY: help menu list test check screenshots $(EXAMPLES)

##@ Help

help: ## Show this help
	@awk 'BEGIN {FS = ":.*##"; printf "$(C) examples\nUsage: make \033[36m<target>\033[0m\n"} \
		/^[a-zA-Z0-9_-]+:.*?##/ { printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2 } \
		/^##@/ { printf "\n\033[1m%s\033[0m\n", substr($$0, 5) }' $(MAKEFILE_LIST)
	@printf "\n\033[1mExamples\033[0m\n"
	@for e in $(EXAMPLES); do printf "  \033[36m%-12s\033[0m run %s\n" $$e $$e.rs; done

##@ Run

menu: ## Pick examples from a list and run them one after another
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

list: ## Names of the examples in this folder
	@echo $(EXAMPLES)

$(EXAMPLES):
	cd $(ROOT) && cargo run -q -p i3tui-components --example $(C)-$@

##@ Check

test: ## The component's tests (tests/<component>.rs)
	cd $(ROOT) && cargo test -q -p i3tui-components --all-features --test $(C)

check: ## Lint, test and check pictures for this component (make component)
	$(MAKE) -C $(ROOT) component C=$(C)

##@ Docs

screenshots: ## A real terminal's picture of each example, put in its docs page
	cd $(ROOT) && python3 scripts/example-shots.py $(C)
