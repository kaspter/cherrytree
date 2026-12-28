//! T6.5 i18n matrix (spec §7, I-01..I-13): locale resolution, `.po` subset
//! parsing, catalog lookup, fallback and positional formatting.
//!
//! Synthetic `.po` strings live only in this test; the embedded
//! `zh_CN.po` resource is exercised through the real [`I18n::new`] path.

#![forbid(unsafe_code)]

use ct_ui::i18n::{EnvLookup, I18n, Locale, StdEnv, parse_po, resolve_locale};

/// Fixed environment mapping for headless locale tests.
struct MapEnv(&'static [(&'static str, &'static str)]);

impl EnvLookup for MapEnv {
    fn var(&self, key: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.to_string())
    }
}

fn env(pairs: &'static [(&'static str, &'static str)]) -> MapEnv {
    MapEnv(pairs)
}

#[test]
fn i01_english_identity_fallback() {
    let i18n = I18n::new(Some("en"), &StdEnv).expect("en locale builds");
    assert_eq!(i18n.locale, Locale::En);
    assert_eq!(i18n.tr("Insert Table"), "Insert Table");
}

#[test]
fn i02_chinese_catalog_lookup() {
    let i18n = I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses");
    assert_eq!(i18n.locale, Locale::ZhCn);
    assert_eq!(i18n.tr("Insert Table"), "插入表格");
}

#[test]
fn i03_missing_entry_falls_back_to_msgid() {
    let i18n = I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses");
    assert_eq!(
        i18n.tr("Definitely Not A Catalog Key"),
        "Definitely Not A Catalog Key"
    );
}

#[test]
fn i04_empty_msgstr_falls_back_to_msgid() {
    let po = "msgid \"Hello\"\nmsgstr \"\"\n";
    let catalog = parse_po(po).expect("parse synthetic po");
    assert!(catalog.is_empty());
    assert_eq!(catalog.translate("Hello"), "Hello");
}

#[test]
fn i05_continuation_lines_are_concatenated() {
    let po = r#"msgid ""
"First line\n"
"Second line"
msgstr ""
"Translation one\n"
"Translation two"
"#;
    let catalog = parse_po(po).expect("parse synthetic po");
    assert_eq!(catalog.len(), 1);
    assert_eq!(
        catalog.translate("First line\nSecond line"),
        "Translation one\nTranslation two"
    );
}

#[test]
fn i06_escapes_are_decoded() {
    let po = r#"msgid "escapes"
msgstr "quote \" q back \\ tab \t nl \n z"
"#;
    let catalog = parse_po(po).expect("parse synthetic po");
    let translated = catalog.translate("escapes");
    assert!(translated.contains("\" q"), "translated: {translated:?}");
    assert!(translated.contains("back \\"), "translated: {translated:?}");
    assert!(translated.contains('\t'), "translated: {translated:?}");
    assert!(translated.contains('\n'), "translated: {translated:?}");
}

#[test]
fn i07_fuzzy_entry_is_not_stored() {
    let po = "#, fuzzy\nmsgid \"Fuzzy Key\"\nmsgstr \"模糊译文\"\n";
    let catalog = parse_po(po).expect("parse synthetic po");
    assert!(
        catalog.is_empty(),
        "fuzzy entry must not be stored: {:?}",
        catalog.len()
    );
    assert_eq!(catalog.translate("Fuzzy Key"), "Fuzzy Key");
}

#[test]
fn i08_comments_are_ignored() {
    let po = r#"#. extracted from a dialog
#: window.cc:10
#, c-format
msgid "Commented Key"
msgstr "注释译文"
"#;
    let catalog = parse_po(po).expect("parse synthetic po");
    assert_eq!(catalog.translate("Commented Key"), "注释译文");
}

#[test]
fn i09_locale_resolution_matrix() {
    // Explicit override wins over the environment.
    assert_eq!(
        resolve_locale(Some("zh_CN"), &env(&[("LANG", "fr_FR")])),
        Locale::ZhCn
    );

    // Priority: LC_ALL > LC_MESSAGES > LANG.
    assert_eq!(
        resolve_locale(
            None,
            &env(&[
                ("LC_ALL", "fr_FR"),
                ("LC_MESSAGES", "en-US"),
                ("LANG", "de_DE")
            ])
        ),
        Locale::Other
    );
    assert_eq!(
        resolve_locale(None, &env(&[("LC_MESSAGES", "en-US"), ("LANG", "de_DE")])),
        Locale::En
    );
    assert_eq!(
        resolve_locale(None, &env(&[("LANG", "de_DE")])),
        Locale::Other
    );

    // Alias and suffix grouping (spec §5 table).
    let cases = [
        ("en", Locale::En),
        ("en_US", Locale::En),
        ("en-GB", Locale::En),
        ("en_GB.UTF-8", Locale::En),
        ("zh_CN", Locale::ZhCn),
        ("zh-CN", Locale::ZhCn),
        ("zh_CN.UTF-8", Locale::ZhCn),
        ("zh", Locale::ZhCn),
        ("zh-Hans", Locale::ZhCn),
        ("zh-Hans-CN", Locale::ZhCn),
        ("fr_FR", Locale::Other),
        ("de_DE", Locale::Other),
        ("C", Locale::Other),
        ("POSIX", Locale::Other),
        ("", Locale::Other),
    ];
    let no_env = env(&[]);
    for (raw, expected) in cases {
        assert_eq!(resolve_locale(Some(raw), &no_env), expected, "locale {raw}");
    }

    // Unset / empty environment falls back to Other.
    assert_eq!(resolve_locale(None, &env(&[])), Locale::Other);
    assert_eq!(resolve_locale(None, &env(&[("LANG", "")])), Locale::Other);
}

#[test]
fn i10_positional_formatting_substitutes_in_order() {
    let i18n = I18n::new(Some("en"), &StdEnv).expect("en locale builds");
    assert_eq!(
        i18n.tr_fmt("The node '%s' has %d links", &["alpha", "3"]),
        "The node 'alpha' has 3 links"
    );
}

#[test]
fn i11_short_and_surplus_args_are_safe() {
    let i18n = I18n::new(Some("en"), &StdEnv).expect("en locale builds");
    // Short arguments: remaining placeholder stays verbatim.
    assert_eq!(i18n.tr_fmt("%s and %d", &["only"]), "only and %d");
    // Surplus arguments are ignored.
    assert_eq!(i18n.tr_fmt("%s %d", &["a", "b", "c"]), "a b");
    // Unknown % sequence is kept verbatim.
    assert_eq!(i18n.tr_fmt("width %5d end", &["9"]), "width %5d end");
}

#[test]
fn i12_embedded_resource_parses_and_hits_known_key() {
    let i18n = I18n::new(Some("zh_CN"), &StdEnv).expect("embedded po parses");
    assert_eq!(i18n.locale, Locale::ZhCn);
    assert!(i18n.catalog_len() > 0, "embedded catalog must not be empty");
    assert_eq!(i18n.tr("Insert Table"), "插入表格");
}

#[test]
fn i13_other_language_falls_back_to_msgid() {
    let i18n = I18n::new(Some("fr_FR"), &StdEnv).expect("fr locale builds");
    assert_eq!(i18n.locale, Locale::Other);
    assert_eq!(i18n.tr("Insert Table"), "Insert Table");
}

#[test]
fn statusbar_label_chain_translates_under_chinese() {
    let zh = I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses");
    assert_eq!(ct_ui::statusbar::translate_label(&zh, "Word Count"), "字数");
    assert_eq!(
        ct_ui::statusbar::translate_label(&zh, "Date Created"),
        "创建日期"
    );
    let en = I18n::new(Some("en"), &StdEnv).expect("en locale builds");
    assert_eq!(
        ct_ui::statusbar::translate_label(&en, "Word Count"),
        "Word Count"
    );
}
