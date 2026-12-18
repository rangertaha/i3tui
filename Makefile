.PHONY: docs

# Same build the Pages workflow runs.
docs:
	sphinx-build -W --keep-going -b html docs docs/_build/html
