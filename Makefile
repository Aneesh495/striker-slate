SHELL := /bin/zsh
CARGO := cargo
BIN := target/release/striker-slate
TSC := $(shell command -v tsc 2>/dev/null || echo /Users/aneeshkrishna/.local/share/dev-toolkit/npm/bin/tsc)
PYTHON := python3
DOT := dot

.PHONY: all bootstrap doctor build test demo oracle-check train tournament calibrate acceptance verify neg-controls docs lint-docs plots loc-audit release clean

all: build

bootstrap:
	@echo "Checking Striker Slate toolchains..."
	@$(CARGO) --version
	@rustc --version
	@$(PYTHON) --version
	@node --version
	@test -x "$(TSC)" || (echo "tsc not found" && exit 1)
	@command -v $(DOT) >/dev/null || (echo "graphviz dot not found" && exit 1)
	@echo "Bootstrap checks complete."

build:
	@$(CARGO) build --workspace --release
	@if [ -f web/tsconfig.json ]; then "$(TSC)" -p web/tsconfig.json; fi

doctor: build
	@$(BIN) doctor

test:
	@$(CARGO) test --workspace

oracle-check: build
	@$(BIN) oracle-check --scenarios 30000 --out-dir evidence/oracle_30k

train: build
	@$(BIN) train --seeds 3 --out-dir evidence/ml_training

tournament: build
	@$(BIN) tournament --games 200 --out-dir evidence/tournament

calibrate: build
	@$(BIN) calibrate --out-dir evidence/calibration

acceptance: build
	@$(BIN) acceptance --out-dir evidence/acceptance_bundle

verify: build
	@$(BIN) verify --bundle evidence/acceptance_bundle --out evidence/verification_report.json

neg-controls: build
	@$(BIN) neg-controls --bundle evidence/acceptance_bundle --out evidence/neg_controls_report.json

demo: build
	@echo "Starting Striker Slate interactive server on http://127.0.0.1:8788 ..."
	@$(BIN) serve --host 127.0.0.1 --port 8788 --web-dir web

docs:
	@$(PYTHON) scripts/render_diagrams.py
	@$(PYTHON) scripts/lint_docs.py

lint-docs:
	@$(PYTHON) scripts/lint_docs.py

plots:
	@$(PYTHON) scripts/render_plots.py

loc-audit:
	@$(PYTHON) scripts/loc_audit.py

release: test verify neg-controls docs
	@echo "Release gates and verification complete."

clean:
	@$(CARGO) clean
	@rm -rf web/dist
