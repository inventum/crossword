.PHONY: test build dmg validate-puzzles data-thesaurus fill-check

test:
	cargo test --workspace --locked

build: ui-web/node_modules/.bin/tsc
	cargo tauri build --bundles app

dmg: ui-web/node_modules/.bin/tsc
	cargo tauri build --bundles dmg

ui-web/node_modules/.bin/tsc: ui-web/package.json ui-web/package-lock.json
	npm --prefix ui-web ci

validate-puzzles:
	@if [ -f core/tests/puzzle.rs ] && [ -f core/tests/grid.rs ]; then \
		cargo test -p xword-core --locked --test puzzle --test grid; \
	else \
		echo "skip: puzzle and grid tests are not in this tree"; \
	fi

data-thesaurus:
	@if [ -n "$(WN_DIR)" ] && [ -n "$(LEXICON_DIR)" ] && [ -f scripts/build_thesaurus.py ]; then \
		python3 scripts/build_thesaurus.py --wn-dir "$(WN_DIR)" --out "$(LEXICON_DIR)/thesaurus.json"; \
	else \
		echo "skip: thesaurus build needs WN_DIR, LEXICON_DIR, and scripts/build_thesaurus.py"; \
	fi

fill-check:
	@if [ -n "$(LEXICON_DIR)" ]; then \
		cargo run -p xword-core --locked --bin fill_poc -- --generate 10x10 --words "$(LEXICON_DIR)/fill-cache.txt" --seed 1 --time 5 --node-budget 20000; \
	else \
		echo "skip: LEXICON_DIR is unset"; \
	fi
