# i3tui. Every target with a trailing `## text` comment shows up in
# `make help`.

CARGO ?= cargo
DOCS_PY ?= uv run -q --python 3.13 --with-requirements docs/requirements.txt python

.DEFAULT_GOAL := help
.PHONY: changed help build test component preview fuzz features bench perf-gate clippy fmt fmt-check example examples-list shots shots-check pictures crate-names package-check publish-list docs-rs docs site i3-nested

help: ## Show this help
	@awk 'BEGIN { FS = ":.*##"; printf "Usage: make \033[36m<target>\033[0m [VAR=value]\n\n" } \
		/^[a-zA-Z0-9_-]+:.*?##/ { printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

build: ## Build every crate
	$(CARGO) build --workspace --all-features

# The kernel is tested again without instrumentation, where every call is empty.
test: ## Run every test, and the patched Rune's own
	$(CARGO) test --workspace --all-features
	$(CARGO) test -p i3tui-kernel --no-default-features
	$(CARGO) test --manifest-path vendor/rune/Cargo.toml --target-dir target/vendor --lib budget_limits

changed: SHELL := /bin/bash
changed: ## Lint and test only the crates changed since main, quietly (the whole run is make test)
	@crates=$$( { git diff --name-only main...HEAD; git diff --name-only HEAD; git ls-files --others --exclude-standard; } \
		| sed -n 's|^crates/\([^/]*\)/.*|\1|p' | sort -u ); \
	if [ -z "$$crates" ]; then echo "nothing changed since main"; exit 0; fi; \
	echo "changed: $$crates"; \
	args=$$(for c in $$crates; do printf -- '-p %s ' $$c; done); \
	$(CARGO) clippy -q $$args --all-targets --all-features -- -D warnings && \
	$(CARGO) test -q $$args --all-features 2>&1 | grep -E '^test result: FAILED|panicked at|^error|^failures:|^    [a-z_:]+$$' ; \
	status=$${PIPESTATUS[0]}; [ $$status -eq 0 ] && echo "all passed"; exit $$status

component: ## One component's lint, tests and docs pictures, in seconds (C=file_browser)
	@test -n "$(C)" || { echo "make component C=NAME, NAME as in crates/i3tui-components/src/NAME.rs"; exit 2; }
	@test -f crates/i3tui-components/src/$(C).rs || test -f crates/i3tui-components/src/$(C)/mod.rs || { echo "no crates/i3tui-components/src/$(C).rs or $(C)/mod.rs"; exit 2; }
	@# Its own targets only: the library, its test file and its examples.
	@targets="--lib"; \
	test -f crates/i3tui-components/tests/$(C).rs && targets="$$targets --test $(C)"; \
	for f in crates/i3tui-components/examples/$(C)/*.rs; do \
		test -f "$$f" && targets="$$targets --example $(C)-$$(basename $$f .rs)"; \
	done; \
	$(CARGO) clippy -q -p i3tui-components --all-features $$targets -- -D warnings
	$(CARGO) test -q -p i3tui-components --all-features --lib -- $(C)::
	@if [ -f crates/i3tui-components/tests/$(C).rs ]; then \
		$(CARGO) test -q -p i3tui-components --all-features --test $(C); \
	else echo "no crates/i3tui-components/tests/$(C).rs yet"; fi
	@dir=crates/i3tui-components/examples/$(C); \
	if ls $$dir/*.rs >/dev/null 2>&1; then \
		test -f $$dir/Makefile || { echo "$$dir has no Makefile: copy one from another component's folder"; exit 1; }; \
		for f in $$dir/*.rs; do e=$(C)-$$(basename $$f .rs); \
			grep -q "name = \"$$e\"" crates/i3tui-components/Cargo.toml || { echo "$$f has no [[example]] $$e in crates/i3tui-components/Cargo.toml"; exit 1; }; \
			$(CARGO) build -q -p i3tui-components --all-features --example $$e || exit 1; \
		done; \
	else echo "no examples in $$dir yet"; fi
	$(CARGO) run -q -p i3tui-app --example docshots -- --check $(subst _,-,$(C)) > /dev/null

preview: ## One component alone, live, to try by hand (C=accordion E=one_open; C alone lists its examples)
	@dir=crates/i3tui-components/examples/$(C); \
	if [ -n "$(C)" ] && [ -n "$(E)" ]; then $(CARGO) run -q -p i3tui-components --all-features --example $(C)-$(E); \
	elif [ -n "$(C)" ] && ls $$dir/*.rs >/dev/null 2>&1; then \
		echo "make preview C=$(C) E=WHICH, WHICH one of:"; for f in $$dir/*.rs; do echo "  $$(basename $$f .rs)"; done; \
	else $(CARGO) run -q -p i3tui-app --example preview -- $(C); fi

fuzz: ## The random tests at 2000 cases each, a longer hunt than make test's (local only)
	PROPTEST_CASES=2000 $(CARGO) test --all-features -p i3tui-components --test fuzz --test fuzz_forms --test fuzz_files

i3-nested: ## The i3 client against a real i3 nested in Xephyr (local only, skipped without Xephyr or i3)
	scripts/i3-nested.sh

bench: ## Run the kernel's benches, and a full table's rows rolling
	$(CARGO) bench -p i3tui-kernel --bench frame
	$(CARGO) bench -p i3tui-rows --bench roll

# Timed in release, one test at a time, as the allocator it counts with
# counts every thread. Frame times and memory count on the first run.
# The ratio rows compare two runs on one machine, a busy one can tip
# them over, so they get three tries and all of them must pass in one.
PERF_GATE = $(CARGO) test --release -p i3tui-kernel --test perf_gate -- --ignored --test-threads=1

perf-gate: ## Check the kernel's frame times and memory
	$(PERF_GATE) --skip ratio_
	@for try in 1 2 3; do \
		$(PERF_GATE) ratio_ && exit 0; \
		echo "ratio rows failed on try $$try"; \
	done; exit 1

features: ## Build each crate alone, with its default features and with none
	for p in $$($(CARGO) metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(" ".join(p["name"] for p in json.load(sys.stdin)["packages"]))'); do \
		$(CARGO) check -q -p $$p || exit 1; \
		$(CARGO) check -q -p $$p --no-default-features || exit 1; \
	done

clippy: ## Lint, warnings as errors
	$(CARGO) clippy --workspace --all-targets --all-features -- -D warnings

fmt: ## Format the code
	$(CARGO) fmt --all

fmt-check: ## Check the code is formatted
	$(CARGO) fmt --all -- --check

example: ## Run an example (NAME=gallery; see make examples-list)
	$(CARGO) run -q -p i3tui-app --example $(or $(NAME),tutorial-1)

examples-list: ## List the examples
	@ls crates/i3tui-app/examples | sed 's/\.rs$$//' | grep -v '^support$$'

shots: ## Draw the docs' pictures again
	$(CARGO) run -q -p i3tui-app --example docshots

shots-check: ## Fail, listing them, if a docs picture differs from what the code draws
	$(CARGO) run -q -p i3tui-app --example docshots -- --check > /dev/null

pictures: ## Draw the component and form pictures from the text mockups
	python3 docs/shots/mockups.py

crate-names: ## Check crates.io will take every crate name we publish
	python3 scripts/crate_names.py

package-check: ## Build every crate from its package, as one taken from crates.io
	scripts/package_check.sh

publish-list: ## List the crates a release would publish, in order
	python3 scripts/publish_crates.py

# docs.rs builds on nightly with --cfg docsrs. 1.99 takes the same with
# RUSTC_BOOTSTRAP, so a broken link or badge shows up here first.
docs-rs: ## Build the API docs the way docs.rs does, warnings fail
	RUSTC_BOOTSTRAP=1 RUSTDOCFLAGS="--cfg docsrs -D warnings" $(CARGO) doc --workspace --all-features --no-deps

docs: ## Build the docs into target/docs (needs uv; warnings fail the build)
	python3 docs/shots/check_pictures.py
	$(DOCS_PY) -m sphinx -W --keep-going -b html docs target/docs

site: docs ## Put the docs and the API docs together in _site, as Pages serves them
	$(CARGO) doc --workspace --no-deps --all-features
	contrib/site.sh
