.PHONY: help demo demo-lan demo-reset

help: ## List the commands
	@awk -F ':.*## ' '/^[a-z-]+:.*## / { printf "make %-12s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

demo: ## Run the app locally with example data
	@scripts/demo.sh

demo-lan: ## Like demo, also for phones in your network
	@scripts/demo.sh --lan

demo-reset: ## Like demo, with fresh example data
	@scripts/demo.sh --reset
