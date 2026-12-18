# lsdocs-extras

Part of [lsdocs](https://github.com/lsdocs), a documentation processor
built on an LSP-style protocol, whose parsers, transformers and renderers
are plugins.

`crates/extras` (`lsdocs-extras-plugin`, builtin `extras`): content
features lsdocs adds of its own, neither docutils' nor Sphinx's, in
reStructuredText and Markdown alike: content tabs (`tab-set` /
`tab-item`, sphinx-design's names), which themes show as tabs, and
buttons (`button-link` / `button-ref`, sphinx-design's names), links
themes draw as buttons. It has no settings.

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

## Known limitations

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
- Its hook, `expand`, declares as syntax reads only its directives
  (`directive` items; the host sends it just the documents holding one),
  and writes them (it replaces them with `custom:tab-set`,
  `custom:tab-item` and `custom:button` nodes). It also reads
  what is inside them, such as a button's paragraphs, which it unwraps
  (declared as a write of `paragraph`), and drops any
  `custom:directive_argument` child (undeclared: its directives take
  plain-text arguments, for which parsers make none).

## TODO

- [ ] Inline icons (a role).
- [ ] Admonition overrides and additions (new kinds, custom titles and
      icons).
