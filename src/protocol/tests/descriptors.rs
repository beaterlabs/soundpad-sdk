use std::collections::BTreeSet;

use crate::protocol::command::{
    COMMAND_DESCRIPTORS, Command, CommandId, ResponseShape, SideEffect,
};

#[test]
fn descriptor_table_reconciles_with_58_matrix_forms_and_53_names() {
    assert_eq!(COMMAND_DESCRIPTORS.len(), 58);

    let mut ids = BTreeSet::new();
    let mut matrix_ids = BTreeSet::new();
    let mut test_ids = BTreeSet::new();
    let mut wire_names = BTreeSet::new();

    let mut rc_1_0_0 = 0usize;
    let mut rc_1_1_0 = 0usize;
    let mut rc_1_1_1 = 0usize;
    let mut rc_1_1_2 = 0usize;

    for (idx, desc) in COMMAND_DESCRIPTORS.iter().enumerate() {
        assert_eq!(desc.id.index(), idx);
        assert_eq!(desc.id.descriptor(), desc);
        assert!(ids.insert(desc.id.index()), "duplicate CommandId at {idx}");
        assert!(
            matrix_ids.insert(desc.matrix_id),
            "duplicate matrix ID {}",
            desc.matrix_id
        );
        assert!(
            test_ids.insert(desc.test_id),
            "duplicate test ID {}",
            desc.test_id
        );
        assert_eq!(desc.matrix_id, format!("RC-{:02}", idx + 1));
        assert_eq!(desc.test_id, format!("U-{:02}", idx + 1));

        wire_names.insert(desc.wire_name);

        match desc.min_rc_version {
            (1, 0, 0) => rc_1_0_0 += 1,
            (1, 1, 0) => rc_1_1_0 += 1,
            (1, 1, 1) => rc_1_1_1 += 1,
            (1, 1, 2) => rc_1_1_2 += 1,
            other => panic!("unexpected RC version {other:?}"),
        }
    }

    assert_eq!(ids.len(), 58);
    assert_eq!(matrix_ids.len(), 58);
    assert_eq!(test_ids.len(), 58);
    assert_eq!(wire_names.len(), 53);

    // Matches docs/API_COVERAGE.md: 41 in 1.0.0, 13 in 1.1.0, 1 in 1.1.1, 3 in 1.1.2
    assert_eq!(rc_1_0_0, 41);
    assert_eq!(rc_1_1_0, 13);
    assert_eq!(rc_1_1_1, 1);
    assert_eq!(rc_1_1_2, 3);
}

#[test]
fn overloaded_wire_names_have_distinct_arities_and_descriptors() {
    let do_play: Vec<_> = COMMAND_DESCRIPTORS
        .iter()
        .filter(|d| d.wire_name == "DoPlaySound")
        .collect();
    assert_eq!(do_play.len(), 2);
    assert_eq!(do_play[0].arg_types.len(), 1);
    assert_eq!(do_play[1].arg_types.len(), 3);

    let get_list: Vec<_> = COMMAND_DESCRIPTORS
        .iter()
        .filter(|d| d.wire_name == "GetSoundlist")
        .collect();
    assert_eq!(get_list.len(), 3);
    assert_eq!(get_list[0].arg_types.len(), 0);
    assert_eq!(get_list[1].arg_types.len(), 1);
    assert_eq!(get_list[2].arg_types.len(), 2);
    assert_eq!(get_list[2].multi_arg_separator, ",");

    let add_sound: Vec<_> = COMMAND_DESCRIPTORS
        .iter()
        .filter(|d| d.wire_name == "DoAddSound")
        .collect();
    assert_eq!(add_sound.len(), 3);
    assert_eq!(add_sound[0].arg_types.len(), 1);
    assert_eq!(add_sound[1].arg_types.len(), 2);
    assert_eq!(add_sound[2].arg_types.len(), 3);
}

#[test]
fn side_effects_and_response_shapes_match_matrix_inventory() {
    let read_only_count = COMMAND_DESCRIPTORS
        .iter()
        .filter(|d| d.side_effect == SideEffect::ReadOnly)
        .count();
    let mutating_count = COMMAND_DESCRIPTORS
        .iter()
        .filter(|d| d.side_effect == SideEffect::Mutating)
        .count();

    // 18 query getters + IsAlive() = 19 read-only; 39 mutating commands.
    assert_eq!(read_only_count, 19);
    assert_eq!(mutating_count, 39);
    assert_eq!(
        CommandId::Rc41.descriptor().side_effect,
        SideEffect::ReadOnly
    );
    assert_eq!(
        CommandId::Rc41.descriptor().response_shape,
        ResponseShape::Ack
    );

    // Sample Command::id() consistency check
    assert_eq!(Command::IsAlive.id(), CommandId::Rc41);
    assert_eq!(Command::IsTrial.id(), CommandId::Rc58);
}
