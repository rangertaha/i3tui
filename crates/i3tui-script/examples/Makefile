# Rune scripts drawn with i3tui-script: one in ui/ for each part the `ui`
# module makes, and whole scripts in scripts/ that put them together.
#
# Self-documenting: every target has a `## description` comment and `##@`
# lines start a section. Plain `make` (or `make help`) lists them and the
# examples; `make NAME` runs one full screen.

ROOT    := ../../..
PARTS   := $(basename $(notdir $(wildcard ui/*.rn)))
SCRIPTS := $(basename $(notdir $(wildcard scripts/*.rn)))
RUN     := cargo run -q -p i3tui-script --example run --

.DEFAULT_GOAL := help
.PHONY: help names test check $(PARTS) $(SCRIPTS)

##@ Help

help: ## Show this help
	@awk 'BEGIN {FS = ":.*##"; printf "i3tui-script examples\nUsage: make \033[36m<target>\033[0m\n"} \
		/^[a-zA-Z0-9_-]+:.*?##/ { printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2 } \
		/^##@/ { printf "\n\033[1m%s\033[0m\n", substr($$0, 5) }' $(MAKEFILE_LIST)
	@printf "\n\033[1mOne part each (ui/)\033[0m\n"
	@for e in $(PARTS); do printf "  \033[36m%-12s\033[0m run ui/%s.rn\n" $$e $$e; done
	@printf "\n\033[1mWhole scripts (scripts/)\033[0m\n"
	@for e in $(SCRIPTS); do printf "  \033[36m%-12s\033[0m run scripts/%s.rn\n" $$e $$e; done

names: ## Names of the examples
	@echo $(PARTS) $(SCRIPTS)

$(PARTS):
	cd $(ROOT) && $(RUN) crates/i3tui-script/examples/ui/$@.rn

$(SCRIPTS):
	cd $(ROOT) && $(RUN) crates/i3tui-script/examples/scripts/$@.rn

##@ Check

test: ## The crate's tests, every example run among them
	cd $(ROOT) && cargo test -q -p i3tui-script

check: ## Lint and test the crate
	cd $(ROOT) && cargo clippy -q -p i3tui-script --all-targets -- -D warnings
	cd $(ROOT) && cargo test -q -p i3tui-script
