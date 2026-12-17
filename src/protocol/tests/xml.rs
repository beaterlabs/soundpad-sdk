use core::ops::ControlFlow;
use std::time::{Duration, Instant};

use crate::error::{ProtocolError, XmlErrorKind, XmlLimitKind};
use crate::model::{CategoryIndex, SoundIndex};
use crate::protocol::command::CommandId;
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::{ParsedResponse, parse_response, parse_response_with_control};
use crate::protocol::xml::{DeadlineInstant, FnControl};

#[test]
fn u23_u24_u25_soundlist_empty_singleton_ordered_and_optional_vs_empty_fields() {
    let limits = ProtocolLimits::default_provisional();

    // Empty self-closing and open/close forms
    for xml in [
        br#"<Soundlist/>"#.as_slice(),
        br#"<?xml version="1.0" encoding="UTF-8"?><Soundlist></Soundlist>"#,
    ] {
        for id in [CommandId::Rc23, CommandId::Rc24, CommandId::Rc25] {
            let parsed = parse_response(id, xml, &limits).unwrap();
            match parsed {
                ParsedResponse::SoundList(list) => assert!(list.sounds().is_empty()),
                other => panic!("unexpected variant: {other:?}"),
            }
        }
    }

    // Singleton with present empty attribute (`artist=""`) vs absent optional attributes (`color`, `tag`)
    let singleton = br#"<?xml version="1.0" encoding="UTF-8"?>
<Soundlist>
  <Sound index="1" url="C:\Sounds\ba &amp; dum.mp3" artist="" title="ba &lt;dum&gt; &#x1F600;" duration="0:02" addedOn="2026-01-01" lastPlayedOn="2026-01-02" playCount="15"/>
</Soundlist>"#;

    let ParsedResponse::SoundList(list) =
        parse_response(CommandId::Rc23, singleton, &limits).unwrap()
    else {
        panic!("expected SoundList");
    };
    assert_eq!(list.sounds().len(), 1);
    let s = &list.sounds()[0];
    assert_eq!(s.index(), SoundIndex::new(1).unwrap());
    assert_eq!(s.url_text(), Some(r"C:\Sounds\ba & dum.mp3"));
    assert_eq!(s.artist(), Some("")); // present empty is Some("")
    assert_eq!(s.title(), Some("ba <dum> 😀"));
    assert_eq!(s.color_text(), None); // absent attribute is None
    assert_eq!(s.tag_text(), None);
    assert_eq!(s.play_count(), Some(15));

    // Ordering preservation across multiple entries with optional color & tag present
    let ordered = br##"<Soundlist>
  <Sound index="3" title="Third" color="#ff0000" tag="intro"/>
  <Sound index="1" title="First"/>
</Soundlist>"##;
    let ParsedResponse::SoundList(list) =
        parse_response(CommandId::Rc25, ordered, &limits).unwrap()
    else {
        panic!("expected SoundList");
    };
    assert_eq!(list.sounds().len(), 2);
    assert_eq!(list.sounds()[0].index(), SoundIndex::new(3).unwrap());
    assert_eq!(list.sounds()[0].color_text(), Some("#ff0000"));
    assert_eq!(list.sounds()[0].tag_text(), Some("intro"));
    assert_eq!(list.sounds()[1].index(), SoundIndex::new(1).unwrap());
    assert_eq!(list.sounds()[1].color_text(), None);
    assert_eq!(list.sounds()[1].tag_text(), None);
}

#[test]
fn u53_u54_categories_nested_and_single_category_forms() {
    let limits = ProtocolLimits::default_provisional();

    let tree_xml = br#"<Categories>
  <Category index="0" type="0" name="All" hidden="1">
    <Sound index="1" title="Clip A"/>
  </Category>
  <Category index="2" name="Parent" hidden="false" icon="iVBORw0KGgo=">
    <Category index="3" name="Child" hidden="true">
      <Sound index="2" title="Nested Clip"/>
    </Category>
  </Category>
</Categories>"#;

    let ParsedResponse::CategoryTree(tree) =
        parse_response(CommandId::Rc53, tree_xml, &limits).unwrap()
    else {
        panic!("expected CategoryTree");
    };
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].index, CategoryIndex::new(0).unwrap());
    assert_eq!(tree[0].hidden, Some(true));
    assert_eq!(tree[0].sounds.as_ref().unwrap().len(), 1);
    assert_eq!(tree[1].icon.as_deref(), Some("iVBORw0KGgo="));
    assert_eq!(tree[1].subcategories.len(), 1);
    assert_eq!(
        tree[1].subcategories[0].sounds.as_ref().unwrap()[0].title(),
        Some("Nested Clip")
    );

    // RC-54 supports wrapped single category and direct <Category> provisionally pending P10
    let wrapped_single = br#"<Categories><Category index="2" name="Solo"/></Categories>"#;
    let ParsedResponse::Category(cat1) =
        parse_response(CommandId::Rc54, wrapped_single, &limits).unwrap()
    else {
        panic!("expected Category");
    };
    assert_eq!(cat1.index, CategoryIndex::new(2).unwrap());

    let direct_single = br#"<Category index="2" name="Solo"/>"#;
    let ParsedResponse::Category(cat2) =
        parse_response(CommandId::Rc54, direct_single, &limits).unwrap()
    else {
        panic!("expected Category");
    };
    assert_eq!(cat2.index, CategoryIndex::new(2).unwrap());

    // Zero or multiple top-level categories rejected for RC-54
    assert!(matches!(
        parse_response(CommandId::Rc54, br#"<Categories/>"#, &limits),
        Err(ProtocolError::InvalidXml {
            kind: XmlErrorKind::UnexpectedCategoryCount,
            ..
        })
    ));
    assert!(matches!(
        parse_response(
            CommandId::Rc54,
            br#"<Categories><Category index="1"/><Category index="2"/></Categories>"#,
            &limits,
        ),
        Err(ProtocolError::InvalidXml {
            kind: XmlErrorKind::UnexpectedCategoryCount,
            ..
        })
    ));
}

#[test]
fn m8_xml_rejects_malformed_attribute_boundaries_and_outer_references() {
    let limits = ProtocolLimits::default_provisional();
    let reject = |id, input: &str| {
        assert!(
            matches!(
                parse_response(id, input.as_bytes(), &limits),
                Err(ProtocolError::InvalidXml {
                    kind: XmlErrorKind::Syntax,
                    offset: Some(_),
                    ..
                })
            ),
            "accepted or misclassified {input:?}"
        );
    };

    for id in [CommandId::Rc23, CommandId::Rc24, CommandId::Rc25] {
        for input in [
            r#"<Soundlist><Sound index="1" title="café < 🎵"/></Soundlist>"#,
            r#"<Soundlist><Sound index="1"title="日本語"/></Soundlist>"#,
            r#"<Soundlist future='<x'/>"#,
            r#"<Soundlist a='é'b="2"></Soundlist>"#,
            r#"<?xml version="1.0"encoding="UTF-8"?><Soundlist/>"#,
            r#"<?xml version='1.0'standalone='yes'?><Soundlist/>"#,
            "&#32;<Soundlist/>",
            "<Soundlist/>&#x20;",
            "\n<!--a-->&#x9; \t<!--b--><Soundlist/>",
            "<Soundlist></Soundlist> &#13;\n<!--a-->",
        ] {
            reject(id, input);
        }
    }
    for id in [CommandId::Rc53, CommandId::Rc54] {
        for input in [
            r#"<Categories extra="x<"><Category index="1"/></Categories>"#,
            r#"<Categories><Category index="1"name='日本語'/></Categories>"#,
            r#"<Categories><Category index="1" icon='a<b'/></Categories>"#,
            r#"<Categories><Category index="1"><Sound index="2"artist="a"/></Category></Categories>"#,
        ] {
            reject(id, input);
        }
    }
    reject(CommandId::Rc54, r#"<Category index="1" name='foo<bar'/>"#);
}

#[test]
fn m8_xml_preserves_escaped_unicode_and_whitespace_in_their_legal_contexts() {
    let limits = ProtocolLimits::default_provisional();
    for sep in [" ", "\r", "\n", "\t", "\r\n \t"] {
        let xml = format!(
            "<?xml version='1.0'{sep}encoding=\"UTF-8\"?>\n<!--ok--><Soundlist>\
            &#x20;<Sound index='1'{sep}title=\"café 🎵 &lt; &#60; &#x3C; > '\"\
            {sep}artist='e\u{301} \"日本語\"'{sep}tag='&amp;lt;'/>&#9;</Soundlist>\r\n"
        );
        let ParsedResponse::SoundList(list) =
            parse_response(CommandId::Rc23, xml.as_bytes(), &limits).unwrap()
        else {
            panic!("expected sound list");
        };
        let sound = &list.sounds()[0];
        assert_eq!(sound.title(), Some("café 🎵 < < < > '"));
        assert_eq!(sound.artist(), Some("e\u{301} \"日本語\""));
        assert_eq!(sound.tag_text(), Some("&lt;"));
    }
    let xml = r#"<Category index="1" name="日本語 &#x1F3B5; &lt;" icon='a"b'/>"#;
    let ParsedResponse::Category(node) =
        parse_response(CommandId::Rc54, xml.as_bytes(), &limits).unwrap()
    else {
        panic!("expected category");
    };
    assert_eq!(node.name.as_deref(), Some("日本語 🎵 <"));
    assert_eq!(node.icon.as_deref(), Some("a\"b"));
}

#[test]
fn rejects_dtd_external_entities_pi_duplicate_attrs_roots_and_trailing_content() {
    let limits = ProtocolLimits::default_provisional();
    for (id, xml) in [
        (
            CommandId::Rc23,
            r#"<Soundlist><Sound index="1" title="&nbsp;"/></Soundlist>"#,
        ),
        (
            CommandId::Rc53,
            r#"<Categories><Category index="1" name="&copy;"/></Categories>"#,
        ),
        (CommandId::Rc54, r#"<Category index="1" unknown="&euro;"/>"#),
    ] {
        assert!(matches!(
            parse_response(id, xml.as_bytes(), &limits),
            Err(ProtocolError::InvalidXml { .. })
        ));
    }

    let cases: &[(&[u8], XmlErrorKind)] = &[
        (
            br#"<!DOCTYPE Soundlist [<!ENTITY xxe "bad">]><Soundlist/>"#,
            XmlErrorKind::DtdNotAllowed,
        ),
        (
            br#"<!DOCTYPE Soundlist SYSTEM "http://example.invalid/a.dtd"><Soundlist/>"#,
            XmlErrorKind::DtdNotAllowed,
        ),
        (
            br#"<?xml version="1.0" encoding="ISO-8859-1"?><Soundlist/>"#,
            XmlErrorKind::UnsupportedEncoding,
        ),
        (
            br#"<?xml version="1.0"?><?xml version="1.0"?><Soundlist/>"#,
            XmlErrorKind::Syntax,
        ),
        (
            br#"<?custom target?><Soundlist/>"#,
            XmlErrorKind::ProcessingInstructionNotAllowed,
        ),
        (
            br#"<Soundlist><Sound index="1" title="&custom;"/></Soundlist>"#,
            XmlErrorKind::UnsupportedEntity,
        ),
        (
            br#"<Soundlist>&nbsp;</Soundlist>"#,
            XmlErrorKind::UnsupportedEntity,
        ),
        (
            br#"<Soundlist>&#0;</Soundlist>"#,
            XmlErrorKind::InvalidCharacterReference,
        ),
        (
            br#"<Soundlist><Sound index="1" title="&#x1;"/></Soundlist>"#,
            XmlErrorKind::InvalidCharacterReference,
        ),
        (
            br#"<Soundlist><Sound index="1" index="2"/></Soundlist>"#,
            XmlErrorKind::DuplicateAttribute,
        ),
        (
            br#"<Soundlist><Sound index="1"></Soundlist>"#,
            XmlErrorKind::MismatchedEndTag,
        ),
        (
            br#"<Soundlist><Sound index="1"/>"#,
            XmlErrorKind::MismatchedEndTag,
        ),
        (br#"<Soundlist/><Soundlist/>"#, XmlErrorKind::MultipleRoots),
        (
            br#"<Soundlist/>trailing text"#,
            XmlErrorKind::TrailingContent,
        ),
        (
            br#"<Soundlist>unexpected text</Soundlist>"#,
            XmlErrorKind::UnexpectedText,
        ),
        (
            br#"<Soundlist><![CDATA[cdata]]></Soundlist>"#,
            XmlErrorKind::UnexpectedText,
        ),
        (
            br#"<Soundlist><Unknown/></Soundlist>"#,
            XmlErrorKind::UnexpectedElement,
        ),
        (br#"<Categories/>"#, XmlErrorKind::UnexpectedElement),
        (
            br#"<Soundlist><Sound title="no index"/></Soundlist>"#,
            XmlErrorKind::MissingRequiredAttribute,
        ),
        (
            br#"<Soundlist><Sound index="0"/></Soundlist>"#,
            XmlErrorKind::InvalidAttributeValue,
        ),
        (
            br#"<Soundlist><Sound index="1" playCount="abc"/></Soundlist>"#,
            XmlErrorKind::InvalidAttributeValue,
        ),
        (
            br#"<Soundlist><Sound index="1" playCount="18446744073709551616"/></Soundlist>"#,
            XmlErrorKind::InvalidAttributeValue,
        ),
    ];

    for (xml, expected_kind) in cases {
        let err = parse_response(CommandId::Rc23, xml, &limits).unwrap_err();
        assert!(
            matches!(
                err,
                ProtocolError::InvalidXml { kind, .. } if kind == *expected_kind
            ),
            "expected {expected_kind:?}, got {err:?} for {}",
            String::from_utf8_lossy(xml)
        );
    }
}

#[test]
fn enforces_depth_element_attribute_and_empty_element_limits() {
    // 1. Depth limit (depth 64 passes, depth 65 fails, including Empty leaf at depth 65!)
    let mut limits = ProtocolLimits::default_provisional();
    limits.max_xml_depth = 4;

    // Depth: <Categories> (1) -> <Category> (2) -> <Category> (3) -> <Sound/> (4) => OK
    let at_depth_4 = br#"<Categories><Category index="1"><Category index="2"><Sound index="1"/></Category></Category></Categories>"#;
    assert!(parse_response(CommandId::Rc53, at_depth_4, &limits).is_ok());

    // Depth 5 via Empty element <Sound/> MUST fail Depth limit!
    let at_depth_5_empty = br#"<Categories><Category index="1"><Category index="2"><Category index="3"><Sound index="1"/></Category></Category></Category></Categories>"#;
    assert_eq!(
        parse_response(CommandId::Rc53, at_depth_5_empty, &limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetCategories",
            kind: XmlLimitKind::Depth,
            limit: 4,
            observed: Some(5),
        })
    );

    // 2. Default depth 64 passes, 65 fails
    let default_limits = ProtocolLimits::default_provisional();
    let mut depth64 = String::from("<Categories>");
    for i in 0..63 {
        depth64.push_str(&format!("<Category index=\"{i}\">"));
    }
    for _ in 0..63 {
        depth64.push_str("</Category>");
    }
    depth64.push_str("</Categories>");
    assert!(parse_response(CommandId::Rc53, depth64.as_bytes(), &default_limits).is_ok());

    let mut depth65 = String::from("<Categories>");
    for i in 0..64 {
        depth65.push_str(&format!("<Category index=\"{i}\">"));
    }
    for _ in 0..64 {
        depth65.push_str("</Category>");
    }
    depth65.push_str("</Categories>");
    assert_eq!(
        parse_response(CommandId::Rc53, depth65.as_bytes(), &default_limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetCategories",
            kind: XmlLimitKind::Depth,
            limit: 64,
            observed: Some(65),
        })
    );

    // 3. Element count limit covers both Start and Empty elements
    let mut elem_limits = ProtocolLimits::default_provisional();
    elem_limits.max_xml_elements = 3;
    let three_elems = br#"<Soundlist><Sound index="1"/><Sound index="2"/></Soundlist>"#;
    assert!(parse_response(CommandId::Rc23, three_elems, &elem_limits).is_ok());
    let four_elems =
        br#"<Soundlist><Sound index="1"/><Sound index="2"/><Sound index="3"/></Soundlist>"#;
    assert_eq!(
        parse_response(CommandId::Rc23, four_elems, &elem_limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetSoundlist",
            kind: XmlLimitKind::ElementCount,
            limit: 3,
            observed: Some(4),
        })
    );

    // 4. Attribute count limit (32 passes, 33 fails)
    let mut attrs_32 = String::from(r#"<Soundlist><Sound index="1""#);
    for i in 0..31 {
        attrs_32.push_str(&format!(r#" extra{i}="v""#));
    }
    attrs_32.push_str("/></Soundlist>");
    assert!(parse_response(CommandId::Rc23, attrs_32.as_bytes(), &default_limits).is_ok());

    let mut attrs_33 = String::from(r#"<Soundlist><Sound index="1""#);
    for i in 0..32 {
        attrs_33.push_str(&format!(r#" extra{i}="v""#));
    }
    attrs_33.push_str("/></Soundlist>");
    assert_eq!(
        parse_response(CommandId::Rc23, attrs_33.as_bytes(), &default_limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetSoundlist",
            kind: XmlLimitKind::AttributeCount,
            limit: 32,
            observed: Some(33),
        })
    );
}

#[test]
fn enforces_field_icon_cumulative_fragmented_text_and_model_memory_budgets() {
    let default_limits = ProtocolLimits::default_provisional();

    // Ordinary attribute field cap (64 KiB passes, 64 KiB + 1 fails)
    let at_field = format!(
        r#"<Soundlist><Sound index="1" title="{}"/></Soundlist>"#,
        "a".repeat(64 * 1024)
    );
    assert!(parse_response(CommandId::Rc23, at_field.as_bytes(), &default_limits).is_ok());

    let over_field = format!(
        r#"<Soundlist><Sound index="1" title="{}"/></Soundlist>"#,
        "a".repeat(64 * 1024 + 1)
    );
    assert_eq!(
        parse_response(CommandId::Rc23, over_field.as_bytes(), &default_limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetSoundlist",
            kind: XmlLimitKind::FieldBytes,
            limit: 64 * 1024,
            observed: Some(64 * 1024 + 1),
        })
    );

    // Encoded icon attribute cap (2 MiB passes, 2 MiB + 1 fails)
    let at_icon = format!(
        r#"<Categories><Category index="0" icon="{}"/></Categories>"#,
        "A".repeat(2 * 1024 * 1024)
    );
    assert!(parse_response(CommandId::Rc53, at_icon.as_bytes(), &default_limits).is_ok());

    let over_icon = format!(
        r#"<Categories><Category index="0" icon="{}"/></Categories>"#,
        "A".repeat(2 * 1024 * 1024 + 1)
    );
    assert_eq!(
        parse_response(CommandId::Rc53, over_icon.as_bytes(), &default_limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetCategories",
            kind: XmlLimitKind::IconBytes,
            limit: 2 * 1024 * 1024,
            observed: Some(2 * 1024 * 1024 + 1),
        })
    );

    // Cumulative logical field limit across repeated Text + GeneralRef("&#32;") fragments!
    let mut frag_limits = ProtocolLimits::default_provisional();
    frag_limits.max_xml_field_bytes = 16;
    // 10 spaces + &#32; (1 byte) + 6 spaces = 17 logical bytes across 3 parser events (> 16)
    let fragmented_over = b"<Soundlist>          &#32;      </Soundlist>";
    assert_eq!(
        parse_response(CommandId::Rc23, fragmented_over, &frag_limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetSoundlist",
            kind: XmlLimitKind::FieldBytes,
            limit: 16,
            observed: Some(17),
        })
    );

    // Aggregate model memory budget stops repeated minimal <Sound/> elements well below max_response_bytes
    let mut model_limits = ProtocolLimits::default_provisional();
    model_limits.max_xml_model_bytes = 2048;
    let mut repeated_sounds = String::from("<Soundlist>");
    for i in 1..=50 {
        repeated_sounds.push_str(&format!(r#"<Sound index="{i}"/>"#));
    }
    repeated_sounds.push_str("</Soundlist>");
    // Wire payload is ~900 bytes (< 2048), yet 50 Sound structs exceed 2048 bytes model memory!
    assert!(repeated_sounds.len() < model_limits.max_xml_model_bytes);
    assert!(matches!(
        parse_response(CommandId::Rc23, repeated_sounds.as_bytes(), &model_limits),
        Err(ProtocolError::XmlLimitExceeded {
            command: "GetSoundlist",
            kind: XmlLimitKind::ModelBytes,
            limit: 2048,
            ..
        })
    ));
}

#[test]
fn aggregate_model_memory_budget_enforced_across_architectures() {
    let mut limits = ProtocolLimits::default_provisional();
    limits.max_xml_model_bytes = 2048;

    let mut repeated = String::from("<Soundlist>");
    for i in 1..=64 {
        repeated.push_str(&format!(r#"<Sound index="{i}"/>"#));
    }
    repeated.push_str("</Soundlist>");
    assert!(repeated.len() < limits.max_xml_model_bytes);

    let err = parse_response(CommandId::Rc23, repeated.as_bytes(), &limits).unwrap_err();
    assert!(matches!(
        err,
        ProtocolError::XmlLimitExceeded {
            command: "GetSoundlist",
            kind: XmlLimitKind::ModelBytes,
            limit: 2048,
            ..
        }
    ));

    // Also ensure a large icon attribute exceeding max_xml_model_bytes fails BEFORE full model commit
    let big_icon = format!(
        r#"<Categories><Category index="0" icon="{}"/></Categories>"#,
        "B".repeat(4096)
    );
    let err_icon = parse_response(CommandId::Rc53, big_icon.as_bytes(), &limits).unwrap_err();
    assert!(matches!(
        err_icon,
        ProtocolError::XmlLimitExceeded {
            command: "GetCategories",
            kind: XmlLimitKind::ModelBytes,
            limit: 2048,
            ..
        }
    ));
}

#[test]
fn cooperative_deadline_expires_deterministically_without_partial_model() {
    let limits = ProtocolLimits::default_provisional();
    let xml = br#"<Soundlist><Sound index="1"/><Sound index="2"/><Sound index="3"/></Soundlist>"#;

    let mut ticks = 0usize;
    let mut control = FnControl(|| {
        ticks += 1;
        if ticks >= 4 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });

    let err = parse_response_with_control(CommandId::Rc23, xml, &limits, &mut control).unwrap_err();
    assert!(matches!(
        err,
        ProtocolError::DeadlineExceeded {
            command: "GetSoundlist",
            ..
        }
    ));

    // Past DeadlineInstant aborts deterministically without sleeping
    let mut expired = DeadlineInstant(Instant::now() - Duration::from_secs(1));
    let err_instant =
        parse_response_with_control(CommandId::Rc23, xml, &limits, &mut expired).unwrap_err();
    assert!(matches!(
        err_instant,
        ProtocolError::DeadlineExceeded {
            command: "GetSoundlist",
            events_processed: 0,
        }
    ));
}

#[test]
fn validates_protocol_limits_and_additional_xml_boundaries() {
    assert!(ProtocolLimits::default_provisional().validate().is_ok());

    let mut bad = ProtocolLimits::default_provisional();
    bad.max_request_bytes = 0;
    assert!(bad.validate().is_err());

    let mut bad_icon = ProtocolLimits::default_provisional();
    bad_icon.max_xml_icon_bytes = bad_icon.max_xml_field_bytes - 1;
    assert!(bad_icon.validate().is_err());

    // Comment exceeding field cap, XML 1.1 decl, and outside-root cumulative whitespace cap
    let mut small = ProtocolLimits::default_provisional();
    small.max_xml_field_bytes = 8;
    assert!(matches!(
        parse_response(CommandId::Rc23, b"<!--123456789--><Soundlist/>", &small),
        Err(ProtocolError::XmlLimitExceeded {
            kind: XmlLimitKind::FieldBytes,
            ..
        })
    ));
    assert!(matches!(
        parse_response(CommandId::Rc23, b"     &#32;    <Soundlist/>", &small,),
        Err(ProtocolError::XmlLimitExceeded {
            kind: XmlLimitKind::FieldBytes,
            ..
        })
    ));
    assert!(matches!(
        parse_response(
            CommandId::Rc23,
            br#"<?xml version="1.1"?><Soundlist/>"#,
            &ProtocolLimits::default_provisional(),
        ),
        Err(ProtocolError::InvalidXml {
            kind: XmlErrorKind::Syntax,
            ..
        })
    ));

    // Exercise all remaining ProtocolLimits::validate() branches
    let base = ProtocolLimits::default_provisional();
    let invalid_limits = [
        ProtocolLimits {
            max_response_bytes: 0,
            ..base
        },
        ProtocolLimits {
            max_xml_depth: 0,
            ..base
        },
        ProtocolLimits {
            max_xml_elements: 0,
            ..base
        },
        ProtocolLimits {
            max_xml_attributes: 0,
            ..base
        },
        ProtocolLimits {
            max_xml_field_bytes: 0,
            ..base
        },
        ProtocolLimits {
            max_xml_model_bytes: 0,
            ..base
        },
    ];
    for lim in invalid_limits {
        assert!(lim.validate().is_err());
    }
}

#[test]
fn xml_decl_validation_offsets_comment_chars_padded_refs_and_schema_edges() {
    let limits = ProtocolLimits::default_provisional();

    // Valid Decl with standalone="no" + attribute EOL normalization
    let valid_decl =
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><Soundlist><Sound index=\"1\" title=\"a\nb\tc\"/></Soundlist>";
    let ParsedResponse::SoundList(list) =
        parse_response(CommandId::Rc23, valid_decl, &limits).unwrap()
    else {
        panic!("expected SoundList");
    };
    assert_eq!(list.sounds()[0].title(), Some("a b c"));

    // Decl ordering/duplicate/standalone/attribute limits
    let bad_decls: &[&[u8]] = &[
        br#"<!--before--><?xml version="1.0"?><Soundlist/>"#,
        br#" <?xml version="1.0"?><Soundlist/>"#,
        br#"<?xml version="1.0" encoding="UTF-8" encoding="ISO-8859-1"?><Soundlist/>"#,
        br#"<?xml version="1.0" standalone="maybe"?><Soundlist/>"#,
        br#"<?xml version="1.0" standalone="yes" encoding="UTF-8"?><Soundlist/>"#,
        br#"<?xml encoding="UTF-8" version="1.0"?><Soundlist/>"#,
        br#"<?xml version="1.0" extra="1"?><Soundlist/>"#,
        br#"<?xml version="1.0" version="1.0"?><Soundlist/>"#,
        br#"<?xml version="1&#46;0"?><Soundlist/>"#,
    ];
    for bad in bad_decls {
        let err = parse_response(CommandId::Rc23, bad, &limits).unwrap_err();
        assert!(
            matches!(
                err,
                ProtocolError::InvalidXml {
                    kind: XmlErrorKind::Syntax | XmlErrorKind::DuplicateAttribute,
                    ..
                }
            ),
            "expected decl rejection for {:?}, got {err:?}",
            String::from_utf8_lossy(bad)
        );
    }

    // Decl attribute count/field limits
    let mut decl_lim = ProtocolLimits::default_provisional();
    decl_lim.max_xml_attributes = 1;
    assert!(matches!(
        parse_response(
            CommandId::Rc23,
            br#"<?xml version="1.0" encoding="UTF-8"?><Soundlist/>"#,
            &decl_lim,
        ),
        Err(ProtocolError::XmlLimitExceeded {
            kind: XmlLimitKind::AttributeCount,
            ..
        })
    ));

    // Non-zero offset reported accurately for post-read_event errors past byte 0
    let past_zero = br#"<Soundlist><Sound index="1"/><Unexpected/></Soundlist>"#;
    let err = parse_response(CommandId::Rc23, past_zero, &limits).unwrap_err();
    match err {
        ProtocolError::InvalidXml {
            kind: XmlErrorKind::UnexpectedElement,
            offset: Some(pos),
            ..
        } => {
            assert!(pos >= 29, "expected non-zero offset >= 29, got {pos}");
        }
        other => panic!("unexpected error: {other:?}"),
    }

    // Invalid XML 1.0 chars inside Comment and invalid attribute key XML Name
    assert!(matches!(
        parse_response(
            CommandId::Rc23,
            b"<!--bad\x01comment--><Soundlist/>",
            &limits
        ),
        Err(ProtocolError::InvalidXml {
            kind: XmlErrorKind::InvalidCharacterReference,
            ..
        })
    ));
    assert!(matches!(
        parse_response(
            CommandId::Rc23,
            br#"<Soundlist><Sound 1bad="x" index="1"/></Soundlist>"#,
            &limits
        ),
        Err(ProtocolError::InvalidXml {
            kind: XmlErrorKind::Syntax,
            ..
        })
    ));

    // Zero-padded character reference exceeding max_xml_field_bytes
    let mut ref_lim = ProtocolLimits::default_provisional();
    ref_lim.max_xml_field_bytes = 8;
    let padded_ref = b"<Soundlist>&#00000000032;</Soundlist>";
    assert!(matches!(
        parse_response(CommandId::Rc23, padded_ref, &ref_lim),
        Err(ProtocolError::XmlLimitExceeded {
            kind: XmlLimitKind::FieldBytes,
            ..
        })
    ));

    // Leading W3C UTF-8 BOM is handled by quick-xml; trailing/inner BOM is rejected as trailing/unexpected text
    assert!(parse_response(CommandId::Rc23, "\u{FEFF}<Soundlist/>".as_bytes(), &limits).is_ok());
    assert!(matches!(
        parse_response(CommandId::Rc23, "   ".as_bytes(), &limits),
        Err(ProtocolError::InvalidXml {
            kind: XmlErrorKind::MissingRoot,
            ..
        })
    ));

    // Structural mismatches and bad Category attributes rejected
    for invalid_xml in [
        "<Soundlist/>\u{FEFF}".as_bytes(),
        br#"<Soundlist><Sound index="1"><Sound index="2"/></Sound></Soundlist>"#,
        br#"<Categories><Sound index="1"/></Categories>"#,
        br#"<Categories><Category index="-1"/></Categories>"#,
        br#"<Categories><Category index="1" type="abc"/></Categories>"#,
        br#"<Categories><Category index="1" hidden="maybe"/></Categories>"#,
    ] {
        assert!(
            matches!(
                parse_response(CommandId::Rc23, invalid_xml, &limits).or_else(|_| parse_response(
                    CommandId::Rc53,
                    invalid_xml,
                    &limits
                )),
                Err(ProtocolError::InvalidXml { .. })
            ),
            "expected InvalidXml for {:?}",
            String::from_utf8_lossy(invalid_xml)
        );
    }

    // cap - 1 check on field and icon limits
    let below_field = format!(
        r#"<Soundlist><Sound index="1" title="{}"/></Soundlist>"#,
        "b".repeat(limits.max_xml_field_bytes - 1)
    );
    assert!(parse_response(CommandId::Rc23, below_field.as_bytes(), &limits).is_ok());

    let below_icon = format!(
        r#"<Categories><Category index="0" icon="{}"/></Categories>"#,
        "B".repeat(limits.max_xml_icon_bytes - 1)
    );
    assert!(parse_response(CommandId::Rc53, below_icon.as_bytes(), &limits).is_ok());
}
