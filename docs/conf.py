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

# Rune is highlighted as Rust; its `template ${strings}` aren't Rust's,
# highlighted as far as they go without a warning.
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


# The Rust blocks are the facade crate's doctests (crates/i3tui/src/docs.rs).
# Their fences carry rustdoc's words, `rust,no_run` or `rust,compile_fail`
# for what isn't built yet, and lines starting `# ` set up a block without
# being part of what it shows. Shown here as plain Rust, those lines left out.


def _hidden(line):
    """A line rustdoc compiles and doesn't show."""
    line = line.lstrip()
    return line == "#" or (line.startswith("# ") and not line.startswith("##"))


def _rust_blocks(app, doctree):
    from docutils import nodes

    for block in doctree.findall(nodes.literal_block):
        language = block.get("language", "")
        if language != "rust" and not language.startswith("rust,"):
            continue
        block["language"] = "rust"
        shown = "\n".join(line for line in block.astext().split("\n") if not _hidden(line))
        # Sphinx highlights a block only when its source is its text.
        block.rawsource = shown
        block.children = [nodes.Text(shown)]


def setup(app):
    from pygments.lexers import RustLexer

    app.add_lexer("rune", RustLexer)
    app.connect("doctree-read", _rust_blocks)
