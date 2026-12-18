.PHONY: hooks test security check
hooks:  ## enable the git hooks for this clone
	git config core.hooksPath .githooks
test:  ## run the test suite
	uv run pytest -q
security:  ## what the CI security job runs
	uv export --no-hashes --no-emit-project -q > /tmp/reel-notes-requirements.txt
	uvx pip-audit -r /tmp/reel-notes-requirements.txt --no-deps --disable-pip
	uvx bandit -r src -q -ll
	gitleaks git . --no-banner --redact
check: test security  ## everything CI runs
