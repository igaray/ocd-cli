.DEFAULT_GOAL = usage
default: usage

.PHONY: usage
usage:
	@echo "usage:"
	@echo "    build:     build the command"
	@echo "    install:   build in release mode and install ocd with cargo install"
	@echo "    uninstall: remove the ocd installed by cargo install"
	@echo "    fmt:       format the workspace"
	@echo "    fmt-check: check workspace formatting"
	@echo "    lint:      run workspace Clippy checks"
	@echo "    test:      run locked workspace tests"
	@echo "    check:     check formatting, lint and test"
	@echo "    coverage:  run workspace tests and write text and HTML coverage reports"
	@echo "    complexity: rank functions by cognitive complexity"

# Report handwritten workspace code only. Keep the lexer and parser adapter.
COVERAGE_DIR := target/coverage
COVERAGE_FILTER := --ignore-filename-regex '(^|/)mrn_parser\.rs$$'

.PHONY: coverage
coverage:
	cargo llvm-cov --workspace --locked --no-report
	mkdir -p $(COVERAGE_DIR)
	cargo llvm-cov report $(COVERAGE_FILTER) --summary-only > $(COVERAGE_DIR)/summary.txt
	@cat $(COVERAGE_DIR)/summary.txt
	cargo llvm-cov report $(COVERAGE_FILTER) --html --output-dir $(COVERAGE_DIR)

.PHONY: build
build:
	cargo build --release --locked

.PHONY: fmt fmt-check lint test check
fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all --check

lint:
	cargo lint

test:
	cargo test --workspace --locked

check: fmt-check lint test

# The workspace root has no package of its own, so cargo install needs the
# path of the crate that builds the binary.
.PHONY: install
install:
	cargo install --locked --path crates/ocd

.PHONY: uninstall
uninstall:
	cargo uninstall ocd-cli

.PHONY: complexity
# Rank functions by Clippy cognitive complexity, worst first. The enforced limit
# is in clippy.toml; this only reports. Add tests with COMPLEXITY_TARGETS=--all-targets.
COMPLEXITY_TOP ?= 25
COMPLEXITY_TARGETS ?=
complexity:
	@conf="$$(mktemp -d)"; trap 'rm -rf "$$conf"' EXIT; \
	{ grep -v '^cognitive-complexity-threshold' clippy.toml; echo 'cognitive-complexity-threshold = 0'; } > "$$conf/clippy.toml"; \
	limit="$$(sed -n 's/^cognitive-complexity-threshold *= *//p' clippy.toml)"; \
	echo "Cognitive complexity, top $(COMPLEXITY_TOP) (limit $$limit)"; \
	CLIPPY_CONF_DIR="$$conf" cargo clippy --workspace --locked --all-features $(COMPLEXITY_TARGETS) --message-format short -- \
		--cap-lints warn -W clippy::cognitive_complexity 2>&1 \
	| sed -nE 's/^([^:]+):([0-9]+):[0-9]+: .*cognitive complexity of \(([0-9]+)\/.*/\3 \1 \2/p' \
	| sort -u | sort -k1,1nr -k2,2 -k3,3n | head -n $(COMPLEXITY_TOP) \
	| while read -r score file line; do \
		printf '%3s  %s:%s  %s\n' "$$score" "$$file" "$$line" "$$(sed -n "$${line}p" "$$file" | sed -E 's/^ +//; s/ *\{$$//')"; \
	done
