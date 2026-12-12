.DEFAULT_GOAL = usage
default: usage

.PHONY: usage
usage:
	@echo "usage:"
	@echo "    build:     build the command"
	@echo "    install:   build in release mode and install ocd with cargo install"
	@echo "    uninstall: remove the ocd installed by cargo install"
	@echo "    complexity: rank functions by cognitive complexity"

.PHONY: build
build:
	cargo build --release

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
