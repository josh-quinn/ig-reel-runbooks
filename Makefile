.PHONY: hooks lint test app security check
hooks:  ## enable the git hooks for this clone
	git config core.hooksPath .githooks
lint:  ## ruff, as in CI
	uvx ruff@0.17.8 check src tests
test:  ## run the test suite
	uv run pytest -q
app:  ## format, lint and test the app
	cd app && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked && cargo build --locked

security:  ## what the CI security job runs; needs cargo-audit (cargo install cargo-audit --locked)
	uv export --no-hashes --no-emit-project -q > /tmp/reel-runbooks-requirements.txt
	uvx pip-audit -r /tmp/reel-runbooks-requirements.txt --no-deps --disable-pip --ignore-vuln CVE-2026-137940
	uvx bandit -r src -q -ll
	cd app && cargo audit
	gitleaks git . --no-banner --redact
check: lint app test security  ## everything CI runs
