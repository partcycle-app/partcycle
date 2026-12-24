.PHONY: help demo demo-reset

help: ## List the commands
	@awk -F ':.*## ' '/^[a-z-]+:.*## / { printf "make %-12s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

demo: ## Run the app locally with example data
	@scripts/demo.sh

demo-reset: ## The same, with fresh example data
	@scripts/demo.sh --reset
