# One component's examples, named after the folder.
#
# Self-documenting: every target has a `## description` comment and `##@`
# lines start a section. Plain `make` (or `make help`) lists them and the
# examples; `make NAME` runs one, `make menu` runs them one after another.

C        := $(notdir $(CURDIR))
ROOT     := ../../../..
EXAMPLES := $(basename $(wildcard *.rs))
SHELL    := bash
# The rest example needs RestSource.
FEATURES := --features rest

.DEFAULT_GOAL := help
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
	@cd $(ROOT) && cargo build -q -p i3tui-components $(FEATURES) $(addprefix --example $(C)-,$(EXAMPLES))
	@while true; do \
		echo; echo "$(C) examples: $(EXAMPLES)"; \
		read -r -p "run which (Enter quits)? " pick || break; \
		[ -z "$$pick" ] && break; \
		if [[ " $(EXAMPLES) " == *" $$pick "* ]]; then \
			(cd $(ROOT) && cargo run -q -p i3tui-components $(FEATURES) --example $(C)-$$pick); \
		else echo "no example $$pick"; fi; \
	done

list: ## Names of the examples in this folder
	@echo $(EXAMPLES)

$(EXAMPLES):
	cd $(ROOT) && cargo run -q -p i3tui-components $(FEATURES) --example $(C)-$@

##@ Check

test: ## The component's tests (tests/<component>.rs)
	cd $(ROOT) && cargo test -q -p i3tui-components --all-features --test $(C)

check: ## Lint, test and check pictures for this component (make component)
	$(MAKE) -C $(ROOT) component C=$(C)

##@ Docs

screenshots: ## A real terminal's picture of each example, in target/screenshots
	cd $(ROOT) && python3 scripts/example-shots.py $(C)
