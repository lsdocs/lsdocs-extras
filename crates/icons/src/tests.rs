#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;

#[cfg(all(
    feature = "material",
    feature = "octicons",
    feature = "fontawesome",
    feature = "simple"
))]
#[test]
fn finds_an_icon_of_each_pack() {
    for (name, pack) in [
        ("material/library", "material"),
        ("octicons/git-branch-16", "octicons"),
        ("fontawesome/solid/star", "fontawesome"),
        ("simple/github", "simple"),
    ] {
        let found = find(name).unwrap();
        assert_eq!(found.pack.name, pack);
        assert!(!found.pack.license.is_empty() && found.pack.url.starts_with("https://"));
        assert!(found.svg.contains("<svg"), "{name}: {}", found.svg);
    }
}

#[test]
fn unknown_names() {
    for name in [
        "",
        "library",
        "nopack/library",
        "material/no-such-icon",
        "material/",
        "fontawesome/star",
        "Material/library",
    ] {
        assert!(find(name).is_none(), "{name}");
    }
    assert!(is_pack_name("material/no-such-icon"));
    assert!(is_pack_name("simple/"));
    for name in ["material", "nopack/library", "images/logo.svg", ""] {
        assert!(!is_pack_name(name), "{name}");
    }
}

/// CC-BY-4.0 asks for credit, which is a comment in each icon.
#[cfg(feature = "fontawesome")]
#[test]
fn font_awesome_is_credited() {
    let svg = find("fontawesome/brands/rust").unwrap().svg;
    assert!(
        svg.contains("<!--") && svg.contains("fontawesome.com"),
        "{svg}"
    );
}

#[test]
fn ratios() {
    let svg =
        |attrs: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" {attrs}><path/></svg>");
    for (attrs, expected) in [
        ("viewBox=\"0 0 640 512\"", 1.25),
        ("viewBox=\"0,0,640,512\"", 1.25),
        ("viewBox=\" 0 , 0 , 640 , 512 \"", 1.25),
        ("viewBox='-5 -5 10 20' width=\"10\" height=\"10\"", 0.5),
        ("width=\"30\" height=\"20\"", 1.5),
        ("width=\"30px\" height=\"20px\"", 1.5),
        ("width=\"100%\" height=\"20\"", 1.0),
        ("width=\"3em\" height=\"20px\"", 1.0),
        ("viewBox=\"0 0 0 0\"", 1.0),
        ("viewBox=\"0 0 10\" width=\"30\" height=\"20\"", 1.5),
        ("", 1.0),
    ] {
        assert_eq!(ratio(&svg(attrs)), Some(expected), "{attrs}");
    }
    let prolog = "\u{feff}<?xml version=\"1.0\"?>\n<!-- a > b -->\n<!DOCTYPE svg PUBLIC \"x\" \"y\" [<!ENTITY w \"1\">]>\n";
    assert_eq!(
        ratio(&(prolog.to_owned() + &svg("viewBox=\"0 0 2 1\""))),
        Some(2.0)
    );
    for text in [
        "",
        "svg",
        "<html/>",
        "<svg viewBox=\"0 0 1 1\"/>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\">",
    ] {
        assert_eq!(ratio(text), None, "{text}");
    }
}

#[cfg(all(feature = "material", feature = "octicons", feature = "simple"))]
#[test]
fn titles() {
    for (name, title) in [
        ("simple/github", "GitHub"),
        ("material/account-box", "Account box"),
        ("octicons/git-branch-16", "Git branch"),
    ] {
        assert_eq!(find(name).unwrap().title, title);
    }
}

#[cfg(feature = "fontawesome")]
#[test]
fn font_awesome_titles_are_its_labels() {
    assert_eq!(find("fontawesome/brands/rust").unwrap().title, "Rust");
    assert_eq!(find("fontawesome/solid/star").unwrap().ratio, 1.125);
}

#[cfg(feature = "simple")]
#[test]
fn own_licenses() {
    assert_eq!(
        find("simple/sass").unwrap().license,
        Some("CC-BY-NC-SA-3.0")
    );
    assert_eq!(find("simple/github").unwrap().license, None);
}

/// Run by `cargo test -p lsdocs-icons --no-default-features --features
/// material`.
#[cfg(all(feature = "material", not(feature = "simple")))]
#[test]
fn a_pack_can_be_left_out() {
    assert!(find("material/library").is_some());
    assert!(find("simple/github").is_none());
    assert!(is_pack_name("simple/github"));
}
