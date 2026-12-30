//! T10.3 editable rich-content command surface tests.
//!
//! The GPUI entity (`EditablePane::new`) needs the gpui-kit `test-support`
//! feature, which this crate does not enable (write-scope: no Cargo changes).
//! Entity construction and real dispatch are verified at the pure command
//! mapping / policy level here; real window, table, list and image interaction
//! is deferred to the T10.6 end-to-end script.
//!
//! Every wrapper maps to a gpui-rich native [`RichCommand`] variant and is
//! dispatched through the user-gated `dispatch_command` path; the programmatic
//! dispatcher must never appear in the pane source.

#![forbid(unsafe_code)]

use ct_editor::{
    ActiveTableContext, BlockId, ColumnSpec, CommandOutcome, CommandSource, EditablePane,
    GridCommand, InlineObjectId, InlineStyle, InteractionPolicy, LinkTarget, ListKind, MarkKind,
    NumberStyle, RichCommand, TextAlign,
};

// --- Table command mapping -------------------------------------------------

#[test]
fn table_insert_command_builds_expected_variant() {
    let command = EditablePane::table_insert_command(3, 2, true);
    match command {
        RichCommand::InsertTable {
            rows,
            columns,
            with_header,
        } => {
            assert_eq!(rows, 3);
            assert_eq!(columns, 2);
            assert!(with_header);
        }
        other => panic!("unexpected command: {other:?}"),
    }
    assert_eq!(command.command_id(), "rich.table.insert");
}

#[test]
fn table_structure_commands_map_to_expected_ids_and_fields() {
    let after = RichCommand::InsertTableRow { after: true };
    assert_eq!(after.command_id(), "rich.table.insert_row");
    match after {
        RichCommand::InsertTableRow { after } => assert!(after),
        other => panic!("unexpected: {other:?}"),
    }

    let before = RichCommand::InsertTableRow { after: false };
    match before {
        RichCommand::InsertTableRow { after } => assert!(!after),
        other => panic!("unexpected: {other:?}"),
    }

    assert_eq!(
        RichCommand::DeleteTableRow.command_id(),
        "rich.table.delete_row"
    );
    assert_eq!(
        RichCommand::InsertTableColumn { after: true }.command_id(),
        "rich.table.insert_column"
    );
    assert_eq!(
        RichCommand::DeleteTableColumn.command_id(),
        "rich.table.delete_column"
    );
    assert_eq!(
        RichCommand::MergeTableCells.command_id(),
        "rich.table.merge_cells"
    );
    assert_eq!(
        RichCommand::SplitTableCell.command_id(),
        "rich.table.split_cell"
    );

    let forward = RichCommand::NavigateTableCell { forward: true };
    assert_eq!(forward.command_id(), "rich.table.navigate_cell");
    match forward {
        RichCommand::NavigateTableCell { forward } => assert!(forward),
        other => panic!("unexpected: {other:?}"),
    }
    let backward = RichCommand::NavigateTableCell { forward: false };
    match backward {
        RichCommand::NavigateTableCell { forward } => assert!(!forward),
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn table_set_columns_carries_table_id_and_width_specs() {
    let command = RichCommand::SetTableColumns {
        table_id: BlockId(7),
        columns: vec![
            ColumnSpec::FixedPt(120.0),
            ColumnSpec::Ratio(0.5),
            ColumnSpec::Auto,
        ],
    };
    assert_eq!(command.command_id(), "rich.table.set_columns");
    match command {
        RichCommand::SetTableColumns { table_id, columns } => {
            assert_eq!(table_id, BlockId(7));
            assert_eq!(columns.len(), 3);
            assert_eq!(columns[0], ColumnSpec::FixedPt(120.0));
            assert_eq!(columns[1], ColumnSpec::Ratio(0.5));
            assert_eq!(columns[2], ColumnSpec::Auto);
        }
        other => panic!("unexpected: {other:?}"),
    }
}

// --- Code block command mapping -------------------------------------------

#[test]
fn code_block_commands_map_to_expected_variants() {
    assert_eq!(
        RichCommand::ToggleCodeBlock.command_id(),
        "rich.format.toggle_code_block"
    );

    let lang = RichCommand::SetCodeBlockLanguage(Some("rust".to_owned()));
    assert_eq!(lang.command_id(), "rich.format.set_code_block_language");
    match lang {
        RichCommand::SetCodeBlockLanguage(Some(language)) => assert_eq!(language, "rust"),
        other => panic!("unexpected: {other:?}"),
    }

    let cleared = RichCommand::SetCodeBlockLanguage(None);
    match cleared {
        RichCommand::SetCodeBlockLanguage(None) => {}
        other => panic!("unexpected: {other:?}"),
    }

    let copy = RichCommand::CopyCodeBlock(BlockId(3));
    assert_eq!(copy.command_id(), "rich.clipboard.copy_code_block");
    match copy {
        RichCommand::CopyCodeBlock(id) => assert_eq!(id, BlockId(3)),
        other => panic!("unexpected: {other:?}"),
    }

    let activate = RichCommand::ActivateCodeBlockLanguage {
        block_id: BlockId(3),
    };
    assert_eq!(
        activate.command_id(),
        "rich.view.activate_code_block_language"
    );
}

// --- List / checklist command mapping --------------------------------------

#[test]
fn list_and_checklist_commands_map_to_expected_variants() {
    let bullet = RichCommand::ToggleList(ListKind::Bullet);
    assert_eq!(bullet.command_id(), "rich.format.toggle_list");
    match bullet {
        RichCommand::ToggleList(ListKind::Bullet) => {}
        other => panic!("unexpected: {other:?}"),
    }

    let ordered = RichCommand::ToggleList(ListKind::Ordered(NumberStyle::Decimal));
    match ordered {
        RichCommand::ToggleList(ListKind::Ordered(NumberStyle::Decimal)) => {}
        other => panic!("unexpected: {other:?}"),
    }

    let checklist = RichCommand::ToggleList(ListKind::Checklist);
    match checklist {
        RichCommand::ToggleList(ListKind::Checklist) => {}
        other => panic!("unexpected: {other:?}"),
    }

    let toggle = RichCommand::ToggleChecklistItem(BlockId(11));
    assert_eq!(toggle.command_id(), "rich.edit.toggle_checklist_item");
    match toggle {
        RichCommand::ToggleChecklistItem(id) => assert_eq!(id, BlockId(11)),
        other => panic!("unexpected: {other:?}"),
    }

    assert_eq!(RichCommand::Indent.command_id(), "rich.edit.indent");
    assert_eq!(RichCommand::Outdent.command_id(), "rich.edit.outdent");
}

// --- Object / link command mapping -----------------------------------------

#[test]
fn object_and_link_commands_map_to_expected_variants() {
    let resize = RichCommand::ResizeInlineImage {
        block_id: BlockId(2),
        object_id: InlineObjectId(5),
        width_pt: 160.0,
        height_pt: 90.0,
    };
    assert_eq!(resize.command_id(), "rich.edit.resize_inline_image");
    match resize {
        RichCommand::ResizeInlineImage {
            block_id,
            object_id,
            width_pt,
            height_pt,
        } => {
            assert_eq!(block_id, BlockId(2));
            assert_eq!(object_id, InlineObjectId(5));
            assert_eq!(width_pt, 160.0);
            assert_eq!(height_pt, 90.0);
        }
        other => panic!("unexpected: {other:?}"),
    }

    let link = RichCommand::SetLink(Some(LinkTarget {
        href: "https://example.org".to_owned(),
        title: Some("Example".to_owned()),
    }));
    assert_eq!(link.command_id(), "rich.format.set_link");
    match link {
        RichCommand::SetLink(Some(target)) => {
            assert_eq!(target.href, "https://example.org");
            assert_eq!(target.title, Some("Example".to_owned()));
        }
        other => panic!("unexpected: {other:?}"),
    }

    let unlink = RichCommand::SetLink(None);
    match unlink {
        RichCommand::SetLink(None) => {}
        other => panic!("unexpected: {other:?}"),
    }

    let open = RichCommand::OpenLink("node://12".to_owned());
    assert_eq!(open.command_id(), "rich.navigation.open_link");
    match open {
        RichCommand::OpenLink(url) => assert_eq!(url, "node://12"),
        other => panic!("unexpected: {other:?}"),
    }

    let chip = RichCommand::ActivateSmartChip {
        block_id: BlockId(9),
        object_id: InlineObjectId(4),
    };
    assert_eq!(chip.command_id(), "rich.navigation.activate_smart_chip");
    match chip {
        RichCommand::ActivateSmartChip {
            block_id,
            object_id,
        } => {
            assert_eq!(block_id, BlockId(9));
            assert_eq!(object_id, InlineObjectId(4));
        }
        other => panic!("unexpected: {other:?}"),
    }
}

// --- Block / paragraph command mapping ------------------------------------

#[test]
fn block_paragraph_commands_map_to_expected_variants() {
    let heading = RichCommand::SetHeading(Some(2));
    assert_eq!(heading.command_id(), "rich.format.set_heading");
    match heading {
        RichCommand::SetHeading(Some(2)) => {}
        other => panic!("unexpected: {other:?}"),
    }
    let plain = RichCommand::SetHeading(None);
    match plain {
        RichCommand::SetHeading(None) => {}
        other => panic!("unexpected: {other:?}"),
    }

    for align in [
        TextAlign::Left,
        TextAlign::Center,
        TextAlign::Right,
        TextAlign::Justify,
    ] {
        let command = RichCommand::SetTextAlign(align);
        assert_eq!(command.command_id(), "rich.format.set_text_align");
    }

    assert_eq!(
        RichCommand::ToggleBlockquote.command_id(),
        "rich.format.toggle_blockquote"
    );
    assert_eq!(
        RichCommand::InsertSoftBreak.command_id(),
        "rich.edit.insert_soft_break"
    );
    assert_eq!(
        RichCommand::SplitBlock.command_id(),
        "rich.edit.split_block"
    );
    assert_eq!(RichCommand::ExitBlock.command_id(), "rich.edit.exit_block");
    assert_eq!(
        RichCommand::InsertHorizontalRule.command_id(),
        "rich.edit.insert_horizontal_rule"
    );

    let style = RichCommand::SetInlineStyle(InlineStyle::default());
    assert_eq!(style.command_id(), "rich.format.set_inline_style");
}

// --- Re-exported parameter types ------------------------------------------

#[test]
fn re_exported_parameter_types_are_constructible() {
    let block = BlockId(42);
    let object = InlineObjectId(7);
    let _ = ColumnSpec::FixedPt(80.0);
    let _ = ColumnSpec::Ratio(0.25);
    let _ = ColumnSpec::Auto;
    let _ = ListKind::Bullet;
    let _ = ListKind::Ordered(NumberStyle::LowerRoman);
    let _ = ListKind::Checklist;
    let _ = TextAlign::default();
    let target = LinkTarget {
        href: "ctb://note".to_owned(),
        title: None,
    };
    assert_eq!(target.title, None);
    let _ = InlineStyle::default();
    let _ = GridCommand::ClearSelection;

    // Entity-facing query snapshot type is exported for T10.6 wiring.
    let _ = std::marker::PhantomData::<ActiveTableContext>;
    let _ = std::marker::PhantomData::<EditablePane>;
    let _ = ct_editor::install_editor_keybindings;
    assert_eq!(block.0, 42);
    assert_eq!(object.0, 7);
}

// --- Policy gating ----------------------------------------------------------

#[test]
fn viewer_policy_rejects_document_mutations() {
    let viewer = InteractionPolicy::viewer();
    let mutations = [
        RichCommand::InsertTable {
            rows: 2,
            columns: 2,
            with_header: false,
        },
        RichCommand::InsertTableRow { after: true },
        RichCommand::DeleteTableRow,
        RichCommand::ToggleList(ListKind::Bullet),
        RichCommand::ToggleChecklistItem(BlockId(1)),
        RichCommand::ResizeInlineImage {
            block_id: BlockId(1),
            object_id: InlineObjectId(1),
            width_pt: 100.0,
            height_pt: 100.0,
        },
        RichCommand::SetHeading(Some(1)),
        RichCommand::ToggleCodeBlock,
        RichCommand::Indent,
        RichCommand::Outdent,
    ];
    for command in mutations {
        let rejection = viewer.check_command(&command, CommandSource::User);
        assert_eq!(
            rejection,
            Some(CommandOutcome::RejectedReadOnly),
            "viewer should reject {command:?}"
        );
    }
}

#[test]
fn editable_policy_allows_permitted_commands() {
    let editor = InteractionPolicy::editable();
    let permitted = [
        RichCommand::InsertTable {
            rows: 2,
            columns: 2,
            with_header: true,
        },
        RichCommand::InsertTableRow { after: false },
        RichCommand::ToggleList(ListKind::Bullet),
        RichCommand::ToggleChecklistItem(BlockId(1)),
        RichCommand::ResizeInlineImage {
            block_id: BlockId(1),
            object_id: InlineObjectId(1),
            width_pt: 100.0,
            height_pt: 100.0,
        },
        RichCommand::SetLink(None),
        RichCommand::SetHeading(Some(3)),
        RichCommand::SetTextAlign(TextAlign::Center),
        RichCommand::ToggleBlockquote,
        RichCommand::ToggleCodeBlock,
    ];
    for command in permitted {
        assert_eq!(
            editor.check_command(&command, CommandSource::User),
            None,
            "editor should permit {command:?}"
        );
    }
}

#[test]
fn read_only_reader_commands_stay_available_in_viewer() {
    let viewer = InteractionPolicy::viewer();
    // Copy from a code block and opening a link are reader features, not
    // document mutations, so the viewer policy must not reject them.
    assert_eq!(
        viewer.check_command(&RichCommand::CopyCodeBlock(BlockId(1)), CommandSource::User),
        None
    );
    assert_eq!(
        viewer.check_command(
            &RichCommand::OpenLink("https://x".to_owned()),
            CommandSource::User
        ),
        None
    );
}

// --- Boundary robustness ----------------------------------------------------

#[test]
fn zero_dimension_table_command_does_not_panic() {
    let command = EditablePane::table_insert_command(0, 0, false);
    assert_eq!(command.command_id(), "rich.table.insert");
    match command {
        RichCommand::InsertTable {
            rows,
            columns,
            with_header,
        } => {
            assert_eq!(rows, 0);
            assert_eq!(columns, 0);
            assert!(!with_header);
        }
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn image_size_fields_round_trip_through_command() {
    let command = RichCommand::ResizeInlineImage {
        block_id: BlockId(0),
        object_id: InlineObjectId(0),
        width_pt: 0.0,
        height_pt: -1.0,
    };
    match command {
        RichCommand::ResizeInlineImage {
            width_pt,
            height_pt,
            ..
        } => {
            assert_eq!(width_pt, 0.0);
            assert_eq!(height_pt, -1.0);
        }
        other => panic!("unexpected: {other:?}"),
    }
}

// --- Static guard: no programmatic dispatcher in the pane source -----------

#[test]
fn pane_source_never_uses_programmatic_dispatcher() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    let source = std::fs::read_to_string(format!("{manifest_dir}/src/render/editable.rs"))
        .expect("editable.rs should exist");
    assert!(
        !source.contains("dispatch_programmatic_command"),
        "the pane must not bypass InteractionPolicy through dispatch_programmatic_command"
    );
    assert!(
        source.contains("dispatch_command"),
        "commands must flow through the user-gated dispatch_command path"
    );
}

#[test]
fn command_outcomes_remain_distinct() {
    assert_ne!(CommandOutcome::Executed, CommandOutcome::NoOp);
    assert_ne!(CommandOutcome::Executed, CommandOutcome::RejectedReadOnly);
    assert_ne!(CommandOutcome::Executed, CommandOutcome::RejectedByPolicy);
    assert_ne!(
        CommandOutcome::RejectedReadOnly,
        CommandOutcome::RejectedByPolicy
    );
}

// Keep the char-format mark mapping covered alongside the M10 wrappers.
#[test]
fn existing_mark_commands_still_map() {
    assert_eq!(
        RichCommand::ToggleMark(MarkKind::Bold).command_id(),
        "rich.format.toggle_mark"
    );
    assert_eq!(
        RichCommand::ClearFormatting.command_id(),
        "rich.format.clear_formatting"
    );
    assert_eq!(
        RichCommand::AdjustFontSize(1.0).command_id(),
        "rich.format.adjust_font_size"
    );
}
