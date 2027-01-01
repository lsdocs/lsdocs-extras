# lsdocs-icons

The icons of four packs, by name:

```rust
# #[cfg(feature = "material")] {
let icon = lsdocs_icons::find("material/library").unwrap();
assert!(icon.svg.contains("<svg"));
assert_eq!(icon.title, "Library");
assert_eq!(icon.pack.license, "Apache-2.0");
# }
```

The first part of a name is the pack, the rest the icon's slug in it:

| Names | Pack | License | Feature |
|---|---|---|---|
| `material/library` | [Material Design Icons](https://pictogrammers.com/library/mdi/) | Apache-2.0 | `material` |
| `octicons/git-branch-16` (with the size) | [Octicons](https://primer.style/octicons/) | MIT | `octicons` |
| `fontawesome/solid/star` (with the group: `solid`, `regular` or `brands`) | [Font Awesome Free](https://fontawesome.com/search?ic=free) | CC-BY-4.0 | `fontawesome` |
| `simple/github` | [Simple Icons](https://simpleicons.org/) | CC0-1.0 | `simple` |

Every feature is on by default. The SVGs are part of the executable (about
13.5 MB for all four) and come from the crates of
[redist-icons](https://github.com/lsdocs/redist-icons).

- CC-BY-4.0 asks for credit: it is a comment in each of Font Awesome's
  SVGs.
- Some 200 of Simple Icons' brands have a license of their own
  (`Found::license`), a dozen of them for non-commercial use only. Whether
  an icon may be used is for its user to judge.

lsdocs' plugin `extras` uses it for the role `ii` and for the icons of a
site's own admonitions, and its HTML renderer for the icons of a theme.
