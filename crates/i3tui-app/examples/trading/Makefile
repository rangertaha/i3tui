# The trading desk. Every target with a trailing `## text` comment shows
# up in `make help`. From the repo root, `make example NAME=trading` runs
# the desk as `make app` does.

HERE := $(dir $(abspath $(lastword $(MAKEFILE_LIST))))
ROOT := $(abspath $(HERE)/../../../..)
SIMS := $(abspath $(HERE)/../sims)
CARGO ?= cargo
PYTHON ?= python3
# The broker fills against its own copy of the market, so they share these.
SEED ?= 7
SPEED ?= 1
# Where the services keep their pids and logs.
RUN_DIR ?= $(or $(XDG_RUNTIME_DIR),/tmp)/i3tui-trading

.DEFAULT_GOAL := help
.PHONY: help run services stop app shot

help: ## Show this help
	@awk 'BEGIN { FS = ":.*##"; printf "Usage: make \033[36m<target>\033[0m [VAR=value]\n\n" } \
		/^[a-zA-Z0-9_-]+:.*?##/ { printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

run: services ## The simulators, then the desk, then the simulators stopped
	-$(MAKE) --no-print-directory app
	$(MAKE) --no-print-directory stop

# The desk starts its own simulators too. Theirs find the ports taken and
# leave them to these, so both share one pair.
services: ## Start the Python market and broker on ports 7001 and 7002
	@mkdir -p $(RUN_DIR)
	@for sim in market:7001 broker:7002; do \
		name=$${sim%%:*}; port=$${sim##*:}; \
		$(PYTHON) $(SIMS)/$$name.py --listen tcp:$$port --seed $(SEED) --speed $(SPEED) \
			>$(RUN_DIR)/$$name.log 2>&1 & echo $$! >$(RUN_DIR)/$$name.pid; \
		echo "$$name on tcp:$$port, its log in $(RUN_DIR)/$$name.log"; \
	done

stop: ## Stop the simulators `make services` started
	@for pid in $(RUN_DIR)/*.pid; do \
		[ -f "$$pid" ] || continue; \
		kill $$(cat $$pid) 2>/dev/null && echo "stopped $$(basename $$pid .pid)"; \
		rm -f $$pid; \
	done

app: ## Run the desk
	cd $(ROOT) && $(CARGO) run -q -p i3tui-app --example trading

shot: ## Draw the docs' picture of the desk, docs/img/shots/app-trading.svg
	cd $(ROOT) && $(CARGO) run -q -p i3tui-app --example docshots -- app-trading
