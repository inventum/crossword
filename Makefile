.PHONY: test build dmg validate-puzzles data-thesaurus fill-check web wasm daily

WASM_TARGET := wasm32-unknown-unknown
WASM_OUT := ui-web/src/daily/pkg
WASM_ARTIFACT := target/$(WASM_TARGET)/debug/crossword_wasm.wasm
WASM_BINDGEN_VERSION := $(shell awk '/^name = "wasm-bindgen"$$/ {getline; if ($$1 == "version") { gsub(/"/, "", $$3); print $$3; exit }}' Cargo.lock)
WASM_SDK ?= $(HOME)/.cache/crossword-wasm-sdk

DAILY_OUT ?= daily-out
DAILY_DAYS ?= 14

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

web: ui-web/node_modules/.bin/tsc
	npm --prefix ui-web run typecheck
	npm --prefix ui-web test

wasm:
	@set -eu; \
	sdk="$(WASM_SDK)"; \
	mkdir -p "$$sdk/bin"; \
	bg="$$sdk/bin/wasm-bindgen"; \
	if [ ! -x "$$bg" ] || [ "$$("$$bg" --version | awk '{print $$2}')" != "$(WASM_BINDGEN_VERSION)" ]; then \
		case "$$(uname -s)-$$(uname -m)" in \
			Darwin-arm64) triple=aarch64-apple-darwin ;; \
			Darwin-x86_64) triple=x86_64-apple-darwin ;; \
			Linux-x86_64) triple=x86_64-unknown-linux-musl ;; \
			Linux-aarch64) triple=aarch64-unknown-linux-musl ;; \
			*) echo "no wasm-bindgen release for $$(uname -s)-$$(uname -m)"; exit 1 ;; \
		esac; \
		tmp=$$(mktemp -d); \
		curl -fsSL -o "$$tmp/wb.tgz" \
			"https://github.com/rustwasm/wasm-bindgen/releases/download/$(WASM_BINDGEN_VERSION)/wasm-bindgen-$(WASM_BINDGEN_VERSION)-$$triple.tar.gz"; \
		tar -xzf "$$tmp/wb.tgz" -C "$$tmp"; \
		cp "$$tmp/wasm-bindgen-$(WASM_BINDGEN_VERSION)-$$triple/wasm-bindgen" "$$bg"; \
		chmod +x "$$bg"; \
		rm -rf "$$tmp"; \
	fi; \
	libdir=$$(rustc --print target-libdir --target $(WASM_TARGET) 2>/dev/null || true); \
	if [ -d "$$libdir" ]; then \
		cargo_bin=$$(command -v cargo); \
		cargo_env=""; \
	elif command -v rustup >/dev/null 2>&1; then \
		rustup target add $(WASM_TARGET); \
		cargo_bin=$$(command -v cargo); \
		cargo_env=""; \
	else \
		export RUSTUP_HOME="$$sdk/rustup"; \
		export CARGO_HOME="$$sdk/cargo"; \
		mkdir -p "$$CARGO_HOME"; \
		if [ ! -e "$$CARGO_HOME/registry" ] && [ -d "$$HOME/.cargo/registry" ]; then \
			ln -s "$$HOME/.cargo/registry" "$$CARGO_HOME/registry"; \
		fi; \
		if [ ! -e "$$CARGO_HOME/git" ] && [ -d "$$HOME/.cargo/git" ]; then \
			ln -s "$$HOME/.cargo/git" "$$CARGO_HOME/git"; \
		fi; \
		if [ ! -x "$$CARGO_HOME/bin/rustup" ]; then \
			channel=$$(rustc --version | awk '{print $$2}'); \
			tmp=$$(mktemp -d); \
			curl -fsSL -o "$$tmp/rustup.sh" https://sh.rustup.rs; \
			sh "$$tmp/rustup.sh" -y --no-modify-path \
				--default-toolchain "$$channel" --profile minimal --target $(WASM_TARGET); \
			rm -rf "$$tmp"; \
		fi; \
		sdk_lib=$$("$$CARGO_HOME/bin/rustc" --print target-libdir --target $(WASM_TARGET) 2>/dev/null || true); \
		if [ ! -d "$$sdk_lib" ]; then \
			"$$CARGO_HOME/bin/rustup" target add $(WASM_TARGET); \
		fi; \
		cargo_bin="$$CARGO_HOME/bin/cargo"; \
		cargo_env="RUSTUP_HOME=$$RUSTUP_HOME CARGO_HOME=$$CARGO_HOME"; \
	fi; \
	env $$cargo_env "$$cargo_bin" build -p crossword-wasm --locked --target $(WASM_TARGET); \
	mkdir -p $(WASM_OUT); \
	"$$bg" --target web --out-dir $(WASM_OUT) $(WASM_ARTIFACT)

daily:
	@if [ -z "$(LEXICON_DIR)" ]; then \
		echo "skip: LEXICON_DIR is unset"; \
	else \
		cargo run -p xword-core --locked --bin daily -- \
			--lexicon "$(LEXICON_DIR)" \
			--out "$(DAILY_OUT)" \
			--days "$(DAILY_DAYS)" \
			$(if $(DAILY_FROM),--from "$(DAILY_FROM)"); \
	fi
