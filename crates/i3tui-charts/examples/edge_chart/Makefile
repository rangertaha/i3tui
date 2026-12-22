# One component's examples, named after the folder.
#
# Self-documenting: every target has a `## description` comment and `##@`
# lines start a section. Plain `make` (or `make help`) lists them and the
# examples; `make NAME` runs one, `make menu` runs them one after another.

C        := $(notdir $(CURDIR))
ROOT     := ../../../..
EXAMPLES := $(basename $(wildcard *.rs))
SHELL    := bash

.DEFAULT_GOAL := help
.PHONY: help menu list test check $(EXAMPLES)

##@ Help

help: ## Show this help
	@awk 'BEGIN {FS = ":.*##"; printf "$(C) examples\nUsage: make \033[36m<target>\033[0m\n"} \
		/^[a-zA-Z0-9_-]+:.*?##/ { printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2 } \
		/^##@/ { printf "\n\033[1m%s\033[0m\n", substr($$0, 5) }' $(MAKEFILE_LIST)
	@printf "\n\033[1mExamples\033[0m\n"
	@for e in $(EXAMPLES); do printf "  \033[36m%-12s\033[0m run %s\n" $$e $$e.rs; done

##@ Run

menu: ## Pick examples from a list and run them one after another
	@cd $(ROOT) && cargo build -q -p i3tui-charts $(addprefix --example $(C)-,$(EXAMPLES))
	@while true; do \
		echo; echo "$(C) examples: $(EXAMPLES)"; \
		read -r -p "run which (Enter quits)? " pick || break; \
		[ -z "$$pick" ] && break; \
		if [[ " $(EXAMPLES) " == *" $$pick "* ]]; then \
			(cd $(ROOT) && cargo run -q -p i3tui-charts --example $(C)-$$pick); \
		else echo "no example $$pick"; fi; \
	done

list: ## Names of the examples in this folder
	@echo $(EXAMPLES)

$(EXAMPLES):
	cd $(ROOT) && cargo run -q -p i3tui-charts --example $(C)-$@

##@ Check

test: ## The chart crate's tests
	cd $(ROOT) && cargo test -q -p i3tui-charts --all-features

check: ## Format, lint and test the chart crate
	cd $(ROOT) && cargo fmt -p i3tui-charts --check
	cd $(ROOT) && cargo clippy -q -p i3tui-charts --all-targets --all-features -- -D warnings
	cd $(ROOT) && cargo test -q -p i3tui-charts --all-features
