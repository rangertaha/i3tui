"""Sphinx configuration for i3tui's docs: Markdown (MyST) pages in the
pydata theme, which is Bootstrap 5 underneath, laid out the way
getbootstrap.com's docs are. Built by `make docs`, published to GitHub
Pages on release tags by .github/workflows/pages.yml."""

project = "i3tui"
author = "Rangertaha"
copyright = "2026, Rangertaha"

extensions = ["myst_parser", "sphinx_copybutton"]

source_suffix = {".rst": "restructuredtext", ".md": "markdown"}
root_doc = "index"
exclude_patterns = [
    "_build",
    "diagrams/make_dia.py",
    # Each widget's keys, written by make shots and included in its
    # section; not pages of their own.
    "engine/keys",
]

# Rune is written as Rust here; its `template ${strings}` aren't
# Rust's, highlighted as far as they go without a warning.
suppress_warnings = ["misc.highlighting_failure"]

myst_enable_extensions = ["colon_fence", "deflist", "attrs_inline"]
myst_heading_anchors = 4

html_theme = "pydata_sphinx_theme"
html_title = "i3tui"
html_static_path = ["_static"]
html_css_files = ["i3tui.css"]
html_theme_options = {
    "navbar_align": "left",
    "header_links_before_dropdown": 9,
    "show_toc_level": 2,
    "navigation_with_keys": True,
    "secondary_sidebar_items": ["page-toc", "edit-this-page"],
    "use_edit_page_button": True,
    "icon_links": [
        {
            "name": "GitHub",
            "url": "https://github.com/rangertaha/i3tui",
            "icon": "fa-brands fa-github",
        },
    ],
}
html_context = {
    "github_user": "rangertaha",
    "github_repo": "i3tui",
    "github_version": "main",
    "doc_path": "docs",
    "default_mode": "dark",
}

# Copy buttons leave prompts out: `$ make docs` copies as `make docs`.
copybutton_prompt_text = r"\$ "
copybutton_prompt_is_regexp = True
