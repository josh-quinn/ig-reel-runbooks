.PHONY: hooks lint test security check
hooks:  ## enable the git hooks for this clone
	git config core.hooksPath .githooks
lint:  ## ruff, as in CI
	uvx ruff@0.17.8 check src tests
test:  ## run the test suite
	uv run pytest -q
security:  ## what the CI security job runs
	uv export --no-hashes --no-emit-project -q > /tmp/reel-runbooks-requirements.txt
	uvx pip-audit -r /tmp/reel-runbooks-requirements.txt --no-deps --disable-pip --ignore-vuln CVE-2026-137940
	uvx bandit -r src -q -ll
	gitleaks git . --no-banner --redact
check: lint test security  ## everything CI runs
