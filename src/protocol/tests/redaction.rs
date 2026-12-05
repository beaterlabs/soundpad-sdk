use std::error::Error;
use std::path::Path;

use crate::error::{InputError, ProtocolError};
use crate::model::{CategoryIndex, CategoryParent};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::encode::{encode_command, encode_command_into, test_encode_validated_into};
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::parse_response;

fn assert_redacted<E: Error + core::fmt::Debug + core::fmt::Display>(err: &E, secrets: &[&str]) {
    assert!(err.source().is_none(), "unexpected Error::source chain");
    let dbg = format!("{err:?}");
    let disp = format!("{err}");
    for secret in secrets {
        assert!(
            !dbg.contains(secret),
            "Debug output leaked secret {secret:?}: {dbg}"
        );
        assert!(
            !disp.contains(secret),
            "Display output leaked secret {secret:?}: {disp}"
        );
    }
}

#[test]
fn errors_redact_paths_titles_categories_queries_responses_and_icons() {
    let limits = ProtocolLimits::default_provisional();

    let path_secret = "CANARY_SECRET_PATH_TOKEN";
    let query_secret = "CANARY_SECRET_SEARCH_TOKEN";
    let cat_secret = "CANARY_SECRET_CATEGORY_TOKEN";
    let resp_secret = "CANARY_SECRET_RESPONSE_TOKEN";
    let xml_secret = "CANARY_SECRET_XML_TOKEN";
    let icon_secret = "CANARY_SECRET_ICON_BASE64_TOKEN";

    let bad_path = format!(r#"C:\Users\Alice\Private\{path_secret}\clip".mp3"#);
    let err_path = encode_command(
        &Command::AddSound {
            path: Path::new(&bad_path),
        },
        &limits,
    )
    .unwrap_err();
    assert_redacted(&err_path, &[path_secret, "Alice", "clip"]);

    let bad_query = format!("{query_secret}\"injection");
    let err_query = encode_command(&Command::Search { term: &bad_query }, &limits).unwrap_err();
    assert_redacted(&err_query, &[query_secret, "injection"]);

    let bad_cat = format!(r"{cat_secret}\");
    let err_cat = encode_command(
        &Command::AddCategory {
            name: &bad_cat,
            parent: CategoryParent::Root,
        },
        &limits,
    )
    .unwrap_err();
    assert_redacted(&err_cat, &[cat_secret]);

    let oversized_query = format!("{query_secret}{}", "x".repeat(limits.max_request_bytes));
    let err_req_big = encode_command(
        &Command::Search {
            term: &oversized_query,
        },
        &limits,
    )
    .unwrap_err();
    assert_redacted(&err_req_big, &[query_secret]);

    let status_resp = format!("R-404: {resp_secret}");
    let err_status = parse_response(CommandId::Rc01, status_resp.as_bytes(), &limits).unwrap_err();
    assert_redacted(&err_status, &[resp_secret]);

    let ambig_resp = format!("R-404: {resp_secret}");
    let err_ambig = parse_response(CommandId::Rc26, ambig_resp.as_bytes(), &limits).unwrap_err();
    assert_redacted(&err_ambig, &[resp_secret, "R-404"]);

    let bad_enum = format!("STATE_{resp_secret}");
    let err_enum = parse_response(CommandId::Rc28, bad_enum.as_bytes(), &limits).unwrap_err();
    assert_redacted(&err_enum, &[resp_secret]);

    let bad_xml = format!(r#"<Soundlist><Sound index="0" title="{xml_secret}"/></Soundlist>"#);
    let err_xml = parse_response(CommandId::Rc23, bad_xml.as_bytes(), &limits).unwrap_err();
    assert_redacted(&err_xml, &[xml_secret]);

    let bad_icon_xml = format!(
        r#"<Categories><Category index="0" icon="{icon_secret}{}"/></Categories>"#,
        "A".repeat(limits.max_xml_icon_bytes)
    );
    let err_icon = parse_response(CommandId::Rc53, bad_icon_xml.as_bytes(), &limits).unwrap_err();
    assert_redacted(&err_icon, &[icon_secret]);

    // Additional redaction checks: unknown XML tag, entity, container text, mismatched end tag, version/numeric payloads
    let extra_xml_tag = format!("<Soundlist><{xml_secret}/></Soundlist>");
    assert_redacted(
        &parse_response(CommandId::Rc23, extra_xml_tag.as_bytes(), &limits).unwrap_err(),
        &[xml_secret],
    );
    let extra_xml_entity = format!("<Soundlist>&{xml_secret};</Soundlist>");
    assert_redacted(
        &parse_response(CommandId::Rc23, extra_xml_entity.as_bytes(), &limits).unwrap_err(),
        &[xml_secret],
    );
    let extra_xml_text = format!("<Soundlist>{xml_secret}</Soundlist>");
    assert_redacted(
        &parse_response(CommandId::Rc23, extra_xml_text.as_bytes(), &limits).unwrap_err(),
        &[xml_secret],
    );
    let extra_xml_end = format!("<Soundlist></{xml_secret}>");
    assert_redacted(
        &parse_response(CommandId::Rc23, extra_xml_end.as_bytes(), &limits).unwrap_err(),
        &[xml_secret],
    );
    let bad_ver = format!("ver_{resp_secret}");
    assert_redacted(
        &parse_response(CommandId::Rc29, bad_ver.as_bytes(), &limits).unwrap_err(),
        &[resp_secret],
    );
    let bad_num = format!("num_{resp_secret}");
    assert_redacted(
        &parse_response(CommandId::Rc18, bad_num.as_bytes(), &limits).unwrap_err(),
        &[resp_secret],
    );

    // Buffer contract & reservation failures must not leak buffer contents or allocator internals
    let buf_secret = "CANARY_SECRET_BUFFER_TOKEN";
    let mut dirty_buf = format!("DoSearch(\"{buf_secret}\")").into_bytes();
    let err_non_empty =
        encode_command_into(&Command::IsAlive, &limits, &mut dirty_buf).unwrap_err();
    assert_redacted(&err_non_empty, &[buf_secret, "DoSearch"]);

    let mut reserve_buf = Vec::new();
    let err_reserve = test_encode_validated_into(
        &Command::ResetSearch,
        (isize::MAX as usize) + 1,
        usize::MAX,
        &mut reserve_buf,
    )
    .unwrap_err();
    assert!(matches!(
        err_reserve,
        InputError::BufferReservationFailed { .. }
    ));
    assert_redacted(
        &err_reserve,
        &[buf_secret, "CapacityOverflow", "Layout", "RawVec"],
    );

    // Ensure non-error display of CategoryIndex sanity still works
    let _ = CategoryIndex::new(0).unwrap();
    let _: ProtocolError = err_icon;
}
