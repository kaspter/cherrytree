//! Token table contract: property order, value coverage and parse mapping.

#![forbid(unsafe_code)]

use ct_core::{FontFamily, Justification, TextScale, Weight};
use ct_format::{LINK_TYPES, TAG_PROPERTIES, parse_node_markup, token_table};

#[test]
fn tag_properties_match_upstream_order() {
    assert_eq!(
        TAG_PROPERTIES,
        [
            "weight",
            "foreground",
            "background",
            "style",
            "underline",
            "strikethrough",
            "scale",
            "invisible",
            "family",
            "justification",
            "link",
            "indent",
        ]
    );
}

#[test]
fn link_types_are_complete() {
    assert_eq!(LINK_TYPES, ["webs", "node", "fold", "file"]);
}

#[test]
fn token_table_lists_every_property_in_order() {
    let table = token_table();
    assert_eq!(table.len(), TAG_PROPERTIES.len());
    for (def, expected) in table.iter().zip(TAG_PROPERTIES.iter()) {
        assert_eq!(def.property, *expected);
    }
}

#[test]
fn token_definitions_match_upstream_values() {
    let table = token_table();
    for def in table {
        match def.property {
            "weight" => assert_eq!(def.values, ["heavy"]),
            "foreground" | "background" | "link" | "indent" => assert!(def.values.is_empty()),
            "style" => assert_eq!(def.values, ["italic"]),
            "underline" => assert_eq!(def.values, ["single"]),
            "strikethrough" => assert_eq!(def.values, ["true"]),
            "scale" => assert_eq!(
                def.values,
                ["h1", "h2", "h3", "h4", "h5", "h6", "small", "sup", "sub"]
            ),
            "invisible" => assert_eq!(def.values, ["true", "h1", "h2", "h3", "h4", "h5", "h6"]),
            "family" => assert_eq!(def.values, ["monospace"]),
            "justification" => assert_eq!(def.values, ["left", "right", "center", "fill"]),
            _ => panic!("unexpected property: {}", def.property),
        }
    }
}

#[test]
fn every_enumeration_token_parses_to_exact_field_value() {
    for def in token_table() {
        for value in def.values {
            let xml = format!(
                "<node><rich_text {prop}=\"{value}\">x</rich_text></node>",
                prop = def.property
            );
            let content = parse_node_markup(&xml).expect("markup parses");
            let block = &content.blocks[0];
            let span = &block.spans[0].style;
            match def.property {
                "weight" => assert_eq!(span.weight, Some(Weight::Heavy)),
                "style" => assert!(span.italic),
                "underline" => assert!(span.underline),
                "strikethrough" => assert!(span.strikethrough),
                "scale" => assert_eq!(span.scale, TextScale::parse(value)),
                "invisible" => assert!(span.invisible),
                "family" => assert_eq!(span.family, Some(FontFamily::Monospace)),
                "justification" => assert_eq!(block.justification, Justification::parse(value)),
                "foreground" | "background" | "link" | "indent" => unreachable!(),
                _ => unreachable!(),
            }
        }
    }
}
