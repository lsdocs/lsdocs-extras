# lsdocs-extras-plugin

First-party plugin for content features lsdocs adds of its own (not from docutils or Sphinx): content tabs, buttons, inline icons and a site's own admonitions, in reStructuredText and Markdown alike. A plugin of [lsdocs](https://lsdocs.github.io), the documentation processor: what it does and its settings are in [Built-in plugins](https://lsdocs.github.io/plugins/#extras).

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

Source: https://github.com/lsdocs/lsdocs-extras. License: Apache-2.0 OR MIT.
