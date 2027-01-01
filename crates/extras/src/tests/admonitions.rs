//! Admonitions of a site's own, and the settings they come from.

use lsdocs_plugin_sdk::doctree::{Admonition, Collapsible, Node};
use lsdocs_plugin_sdk::testing::{self, TestRun};

use super::icons::{SVG, run, setup, stylesheet, temp, write};
use super::*;

/// A project with these settings of extras.
fn project(settings: &str) -> String {
    let root = temp();
    write(&root, ".config/lsdocs/extras/settings.toml", settings);
    root
}

/// The admonitions of the run's pages, in order.
fn admonitions(run: &TestRun) -> Vec<&Admonition> {
    run.documents
        .iter()
        .flat_map(|(d, _)| d.descendants())
        .filter_map(|n| match n {
            Node::Admonition(a) => Some(a),
            _ => None,
        })
        .collect()
}

fn titles(run: &TestRun) -> Vec<(&str, Option<&str>)> {
    admonitions(run)
        .iter()
        .map(|a| (a.kind.as_str(), a.title.as_deref()))
        .collect()
}

#[tokio::test]
async fn a_new_kind_is_a_directive() {
    let root = project(
        "[admonitions.reading-list]\n[admonitions.quiz]\ntitle = \"Test yourself\"\n\
         [admonitions.bug_report]\n",
    );
    for (source, text) in [
        (
            "a.rst",
            ".. reading-list::\n\n   One.\n\n\
             .. reading-list:: Books *to* read\n   :name: My Books\n   :class: wide\n   :collapsible: open\n\n   Two.\n\n\
             .. quiz::\n   :collapsible:\n\n   Three.\n\n\
             .. bug_report:: :ii:`simple/github`\n",
        ),
        (
            "a.md",
            "```{reading-list}\nOne.\n```\n\n\
             ```{reading-list} Books *to* read\n:name: My Books\n:class: wide\n:collapsible: open\nTwo.\n```\n\n\
             ```{quiz}\n:collapsible:\n\nThree.\n```\n\n\
             ```{bug_report} {ii}`simple/github`\n```\n",
        ),
    ] {
        let run = run(&root, &[(source, text)]).await;
        assert!(run.documents[0].1.is_empty(), "{:?}", run.documents[0].1);
        assert_eq!(
            titles(&run),
            [
                ("reading-list", Some("Reading list")),
                ("reading-list", Some("Books to read")),
                ("quiz", Some("Test yourself")),
                // An icon has no text, and a title is only text.
                ("bug_report", Some("Bug report")),
            ],
            "{source}"
        );
        let all = admonitions(&run);
        assert_eq!(
            all.iter().map(|a| a.collapsible).collect::<Vec<_>>(),
            [
                None,
                Some(Collapsible::Open),
                Some(Collapsible::Closed),
                None
            ]
        );
        assert!(all.iter().all(|a| a.span.is_some()));
        assert_eq!(all[1].children.len(), 1, "{:?}", all[1].children);
        let labels: Vec<(&str, &str, &str)> = run.documents[0]
            .0
            .descendants()
            .filter_map(|n| match n {
                Node::ObjectTarget(t) => Some((t.id.as_str(), t.name.as_str(), t.kind.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(labels, [("my-books", "My Books", "label")], "{source}");
    }
}

/// What is in an admonition is expanded too, in another of the site's.
#[tokio::test]
async fn admonitions_nest() {
    let root = project("[admonitions.quiz]\n");
    let run = run(
        &root,
        &[(
            "a.md",
            "````{quiz}\n```{quiz} Inner\n{ii}`simple/github`\n```\n````\n",
        )],
    )
    .await;
    assert_eq!(
        titles(&run),
        [("quiz", Some("Quiz")), ("quiz", Some("Inner"))]
    );
    assert_eq!(run.entries("icons").len(), 1);
    assert_eq!(run.entries("admonition-kinds").len(), 1);
}

/// The names of the parsers' and sphinx-addons' directives, whichever
/// parsers a project has.
#[test]
fn a_taken_name_is_an_error() {
    for name in [
        "attention",
        "caution",
        "danger",
        "error",
        "hint",
        "important",
        "note",
        "tip",
        "warning",
        "admonition",
        "seealso",
        "todo",
        "versionadded",
        "versionchanged",
        "deprecated",
        "versionremoved",
    ] {
        let error = setup(&project(&format!("[admonitions.{name}]\ntitle = \"x\"\n"))).unwrap_err();
        assert_eq!(
            error,
            format!(
                ".config/lsdocs/extras/settings.toml: admonition `{name}` exists already; \
                 set `override = true` to change it"
            )
        );
        setup(&project(&format!(
            "[admonitions.{name}]\noverride = true\n"
        )))
        .unwrap();
    }
    let error = setup(&project("[admonitions.tab-set]\n")).unwrap_err();
    assert!(
        error.contains("`tab-set` is a directive already"),
        "{error}"
    );
}

#[test]
fn override_defines_no_directive() {
    let root = project("[admonitions.note]\noverride = true\n[admonitions.quiz]\n");
    let setup = setup(&root).unwrap();
    let plugin = plugin();
    let caps = plugin.capabilities_for(&setup);
    let directives: Vec<&str> = caps
        .defines
        .directives
        .iter()
        .map(|d| d.syntax.name.as_str())
        .collect();
    assert!(directives.contains(&"quiz"));
    assert!(!directives.contains(&"note"));
    let hooks: Vec<&str> = caps.hooks.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(hooks, ["expand", "admonitions", "stylesheet"]);
    let selected = caps.hooks[0].node_filter();
    assert!(selected.contains(&"directive:quiz".to_owned()));
    assert!(!selected.contains(&"directive:note".to_owned()));
    let syntax = crate::syntax(&crate::Settings::of(&setup));
    let quiz = syntax.directives.iter().find(|d| d.name == "quiz").unwrap();
    assert!(quiz.description.is_some());
    assert!(quiz.options.values().all(|o| o.description.is_some()));
}

#[test]
fn bad_settings() {
    for (settings, problem) in [
        ("[admonitions.Quiz]\n", "`Quiz` cannot name an admonition"),
        ("[admonitions.\"a b\"]\n", "`a b` cannot name an admonition"),
        ("[admonitions.\"\"]\n", "`` cannot name an admonition"),
        ("[admonitions.\"-\"]\n", "`-` cannot name an admonition"),
        (
            "[admonitions.Note]\noverride = true\n",
            "`Note` cannot name an admonition",
        ),
        (
            "[admonitions.quiz]\ncolor = \"blurple\"\n",
            "`admonitions.quiz.color`: `blurple` is not a color",
        ),
        (
            "[admonitions.quiz]\ncolor = \"#12345\"\n",
            "`#12345` is not a color",
        ),
        ("[admonitions.quiz]\ncolour = \"red\"\n", "colour"),
        ("[admonition.quiz]\n", "admonition"),
        (
            "[admonitions]\nquiz = 1\n",
            "expected a table with an admonition's settings",
        ),
    ] {
        let error = setup(&project(settings)).unwrap_err();
        assert!(error.contains("settings.toml"), "{error}");
        assert!(error.contains(problem), "{error}");
    }
}

/// An icon that is not there is one warning, whether a page has such an
/// admonition or not; the admonition keeps the theme's icon.
#[tokio::test]
async fn an_unknown_icon_in_the_settings() {
    let root = project(
        "[admonitions.quiz]\nicon = \"material/no-such\"\ncolor = \"red\"\n\
         [admonitions.note]\noverride = true\nicon = \"img/none.svg\"\n",
    );
    let quiz = "```{quiz}\nx\n```\n";
    let run = run(&root, &[("a.md", quiz), ("b.md", quiz)]).await;
    assert!(run.documents.iter().all(|(_, d)| d.is_empty()));
    let messages: Vec<&str> = run
        .project_diagnostics
        .iter()
        .map(|d| {
            assert_eq!(d.code.as_deref(), Some("unknown-icon"));
            d.message.as_str()
        })
        .collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    let file = ".config/lsdocs/extras/settings.toml";
    assert!(messages[0].starts_with(&format!(
        "{file}: `admonitions.note.icon`: cannot read the icon `img/none.svg`"
    )));
    assert!(messages[1].starts_with(&format!(
        "{file}: `admonitions.quiz.icon`: Material Design Icons has no icon"
    )));
    let (_, css) = stylesheet(&run, &root).unwrap();
    assert_eq!(
        css,
        ".lsd-admonition[data-kind=\"quiz\"] {\n  --lsd-kind: red;\n}\n"
    );
}

/// The host watches the files the settings name, there or not.
#[test]
fn icon_files_are_settings_files() {
    let root = project(
        "[admonitions.quiz]\nicon = \"img/a.svg\"\n[admonitions.bug]\nicon = \"simple/github\"\n",
    );
    let setup = setup(&root).unwrap();
    assert_eq!(
        setup.config_files,
        [
            "lsdocs/extras/settings.toml".to_owned(),
            format!("{root}/img/a.svg")
        ]
    );
}

/// An override is for every admonition of its kind: a directive's, an
/// alert's, one of another plugin's; not for a title that was written.
#[tokio::test]
async fn override_reaches_every_admonition() {
    let root = project(
        "[admonitions.note]\noverride = true\ntitle = \"Aside\"\n\
         [admonitions.seealso]\noverride = true\ntitle = \"More\"\n\
         [admonitions.tip]\noverride = true\ncolor = \"red\"\n\
         [admonitions.reading_list]\ntitle = \"Books\"\n",
    );
    let setup = setup(&root).unwrap();
    let syntax = crate::syntax(&crate::Settings::of(&setup));
    let (md, _) = lsdocs_parser_markdown::myst::parse_with_syntax(
        "a.md",
        "```{note}\nx\n```\n\n> [!NOTE]\n> x\n\n```{admonition} Mine\n:class: note\nx\n```\n\n\
         ```{tip}\nx\n```\n\n```{admonition} Shelf\n:class: reading_list\nx\n```\n\n\
         - ```{reading_list}\n  x\n  ```\n",
        &syntax,
    );
    let (rst, _) = lsdocs_parser_rst::parse("b.rst", ".. note:: x\n", None, &syntax);
    let mut other = Document::new("c.md");
    other.children = vec![
        Admonition {
            kind: "seealso".into(),
            ..Admonition::default()
        }
        .into(),
        Admonition {
            kind: "warning".into(),
            ..Admonition::default()
        }
        .into(),
    ];
    let run = testing::run(&plugin(), &testing::context(&setup), vec![md, rst, other])
        .await
        .unwrap();
    assert_eq!(
        titles(&run),
        [
            ("note", Some("Aside")),
            ("note", Some("Aside")),
            ("note", Some("Mine")),
            ("tip", None),
            ("reading-list", Some("Shelf")),
            ("reading_list", Some("Books")),
            ("note", Some("Aside")),
            ("seealso", Some("More")),
            ("warning", None),
        ]
    );
    let kinds: Vec<(Option<String>, Value)> = run
        .entries("admonition-kinds")
        .into_iter()
        .map(|e| (e.source, e.value))
        .collect();
    let of = |source: &str, value: Value| (Some(source.to_owned()), value);
    assert_eq!(
        kinds,
        [
            of("a.md", json!({"kind": "note", "title": "Aside"})),
            of("a.md", json!({"kind": "reading-list", "title": "Books"})),
            of("a.md", json!({"kind": "reading_list", "title": "Books"})),
            of("a.md", json!({"kind": "tip", "color": "red"})),
            of("b.rst", json!({"kind": "note", "title": "Aside"})),
            of("c.md", json!({"kind": "seealso", "title": "More"})),
        ]
    );
}

/// The stylesheet has the kinds that pages use, and only those, after the
/// icons.
#[tokio::test]
async fn kinds_in_the_stylesheet() {
    let root = project(
        "[admonitions.quiz]\nicon = \"material/library\"\ncolor = \" #2b9b46 \"\n\
         [admonitions.note]\noverride = true\nicon = \"img/a.svg\"\n\
         [admonitions.bug]\nicon = \"simple/github\"\ncolor = \"red\"\n\
         [admonitions.tip]\noverride = true\ntitle = \"Hint\"\n",
    );
    write(&root, "img/a.svg", SVG);
    let pages = [
        (
            "a.md",
            "```{quiz}\nx\n```\n\n> [!NOTE]\n> x\n\n> [!TIP]\n> x\n",
        ),
        ("b.md", "```{quiz}\nx\n```\n"),
    ];
    let run1 = run(&root, &pages).await;
    assert!(run1.project_diagnostics.is_empty());
    let (_, css) = stylesheet(&run1, &root).unwrap();
    let (icons, rules) = css.split_once("}\n").unwrap();
    assert!(icons.contains("--lsd-ii-material-library: url("));
    assert!(!css.contains("github") && !css.contains("bug") && !css.contains("tip"));
    let variable = icons
        .lines()
        .find_map(|l| l.trim().strip_prefix("--lsd-ii-file-a-"))
        .and_then(|l| l.split_once(':'))
        .map(|(hash, _)| format!("--lsd-ii-file-a-{hash}"))
        .unwrap();
    assert_eq!(
        rules,
        format!(
            ".lsd-admonition[data-kind=\"note\"] {{\n  --lsd-kind-icon: var({variable});\n}}\n\
             .lsd-admonition[data-kind=\"quiz\"] {{\n  --lsd-kind: #2b9b46;\n  \
             --lsd-kind-icon: var(--lsd-ii-material-library);\n}}\n"
        )
    );
    // No page has one: no file.
    let run2 = run(&root, &[("a.md", "Text.\n")]).await;
    assert_eq!(stylesheet(&run2, &root), None);
}

/// A name that is no id as docutils makes them still is one.
#[tokio::test]
async fn names_in_any_script() {
    let root = project("[admonitions.quiz]\n");
    let name = "\u{437}\u{430} \u{43c}\u{435}";
    for (source, text) in [
        ("a.rst", format!(".. quiz::\n   :name: {name}\n\n   x\n")),
        ("a.md", format!("```{{quiz}}\n:name: {name}\nx\n```\n")),
    ] {
        let run = run(&root, &[(source, &text)]).await;
        let id = run.documents[0].0.descendants().find_map(|n| match n {
            Node::ObjectTarget(t) => Some(t.id.clone()),
            _ => None,
        });
        assert_eq!(id, Some(name.replace(' ', "-")), "{source}");
    }
}

/// A title is text: its math is as written, and an icon in it is not one
/// the site uses.
#[tokio::test]
async fn markup_in_titles() {
    let root = project("[admonitions.quiz]\n");
    for (source, text) in [
        (
            "a.rst",
            ".. quiz:: See *the* :math:`x^2` :ii:`simple/github`\n\n   x\n",
        ),
        (
            "a.md",
            "```{quiz} See *the* $x^2$ {ii}`simple/github`\nx\n```\n",
        ),
    ] {
        let run = run(&root, &[(source, text)]).await;
        assert_eq!(titles(&run), [("quiz", Some("See the x^2"))], "{source}");
        assert!(run.entries("icons").is_empty(), "{source}");
    }
}

/// A new kind says nothing about one that exists, and an override nothing
/// about a title with a version.
#[tokio::test]
async fn settings_reach_their_kind_only() {
    let root = project(
        "[admonitions._note]\ncolor = \"red\"\n\
         [admonitions.versionadded]\noverride = true\ntitle = \"New\"\n",
    );
    let setup = setup(&root).unwrap();
    let mut page = Document::new("a.md");
    page.children = vec![
        Admonition {
            kind: "note".into(),
            ..Admonition::default()
        }
        .into(),
        Admonition {
            kind: "versionadded".into(),
            title: Some("Added in version 2.0".into()),
            ..Admonition::default()
        }
        .into(),
    ];
    let run = testing::run(&plugin(), &testing::context(&setup), vec![page])
        .await
        .unwrap();
    assert_eq!(
        titles(&run),
        [
            ("note", None),
            ("versionadded", Some("Added in version 2.0")),
        ]
    );
}
