# lsdocs-extras

Part of [lsdocs](https://github.com/lsdocs), a documentation processor
built on an LSP-style protocol, whose parsers, transformers and renderers
are plugins.

`crates/extras` (`lsdocs-extras-plugin`, builtin `extras`): content
features lsdocs adds of its own, neither docutils' nor Sphinx's, in
reStructuredText and Markdown alike: content tabs (`tab-set` /
`tab-item`, sphinx-design's names), which themes show as tabs, and
buttons (`button-link` / `button-ref`, sphinx-design's names), links
themes draw as buttons; icons in a line of text (the role `ii`); and
admonitions of a site's own, from its settings.

`crates/icons` (`lsdocs-icons`): the icons of Material Design Icons,
Octicons, Font Awesome Free and Simple Icons by name, such as
`material/library`, for the plugin and for the HTML renderer. Its README
lists the packs and their licenses.

Its settings and behavior are described in the lsdocs documentation
(https://lsdocs.github.io, "extras").

## The executable

lsdocs has the plugin built in. The `lsdocs-extras` executable is the same
plugin on its own, for a version other than the one built into lsdocs:
install it with `cargo binstall lsdocs-extras-plugin`,
`pip install lsdocs-extras` or `npm install -g @lsdocs/extras`, then use
it in place of the built-in with

```toml
[[plugins]]
name = "extras"
command = ["lsdocs-extras", "run-plugin"]
```

It has no commands of its own; `--version` prints the plugin's version
and protocol version.

## Icons and admonitions

``:ii:`material/library` `` (``{ii}`material/library` `` in Markdown) draws an
icon in the color and size of the text; ``:ii:`title <material/library>` ``
says what it means to those who cannot see it. A name that ends in `.svg` is
a file, relative to the directory of `lsdocs.toml`.

```toml
# .config/lsdocs/extras/settings.toml
[admonitions.reading-list]     # adds a directive `reading-list`
title = "Reading list"         # of one that is given no title
icon = "material/library"
color = "#2b9b46"

[admonitions.note]             # changes a kind that exists
override = true
icon = "docs/images/pencil.svg"
```

Each icon that pages use is once in the output, as a CSS variable in
`_assets/icons.<hash>.css`. The collections `icons` and `admonition-kinds`
hold the same for other formats.

## Known limitations

- An icon has one color, the text's: it is a shape. An SVG in several
  colors is better an image.
- Titles are plain text in lsdocs' document tree, so an icon in the title
  of an admonition or a tab is not drawn.
- An id made from a heading has the names of its icons in it, since ids are
  made before hooks run. Give the heading a label to choose one.
- The plugin writes the collection `html-assets`, which only an HTML
  renderer reads: without one, lsdocs says that its entries are dropped.
- Of sphinx-design's options, `sync-group`, `selected`, `sync`, `name`,
  `click-parent`, `shadow` and the class options are accepted and
  ignored.
- `button-ref` takes a document name with or without its extension
  (without one, the first file of the site with that stem) or a label,
  used as written (Sphinx would also try the label's id form). `ref-type:
  myst` is treated as `any`. A button's content is its text: paragraphs
  are merged, other blocks kept as they are.
- The plugin's cache key covers the project's file list, so adding or
  removing a file recomputes every page's result.
- Its hook `expand` declares as syntax reads only its directives and its
  role (the host sends it just the documents holding one), and writes them
  (it replaces them with `custom:tab-set`, `custom:tab-item`,
  `custom:button`, `custom:icon` and `admonition` nodes). It also reads
  what is inside them, such as a button's paragraphs, which it unwraps
  (declared as a write of `paragraph`), and drops any
  `custom:directive_argument` child (undeclared; only the directives of the
  settings have one, their title).
