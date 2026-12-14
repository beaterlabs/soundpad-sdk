//! Bounded event-based XML parsing for `GetSoundlist`, `GetCategories`, and `GetCategory`.
//!
//! All XML schemas, optional-attribute sets, and `GetCategory` wrapper shapes
//! remain provisional pending probe P10.
//!
//! Memory domains are tracked separately:
//! - Raw response bytes: caller-provided `&[u8]`/`&str`, bounded by `max_response_bytes`
//!   and borrowed directly without duplicating the XML input document.
//! - Parser-owned stack: open element state bounded by `max_xml_depth`.
//! - Model memory (`MemoryBudget`): conservative accounting for `Sound` and `Category`
//!   structs, `Vec` capacity growth, owned `String` capacities (including decoded values
//!   and encoded icon payloads), and bounded transient attribute unescaping buffers.
//!   This budget bounds SDK-owned allocations and is not an OS process RSS guarantee.

use alloc_helper::MemoryBudget;
use core::mem::size_of;
use core::ops::ControlFlow;
use quick_xml::XmlVersion;
use quick_xml::escape::EscapeError;
use quick_xml::events::Event;
use quick_xml::events::attributes::{AttrError, Attributes};
use quick_xml::reader::Reader;

use crate::error::{ProtocolError, XmlErrorKind, XmlLimitKind};
use crate::model::{CategoryIndex, CategoryNode, Sound, SoundIndex, SoundList, SoundParts};
use crate::protocol::limits::ProtocolLimits;

/// Cooperative cancellation / deadline check hook invoked before parsing,
/// before each XML event, and before expensive attribute decoding.
///
/// Cooperative checks bound parser work without requiring Tokio or a runtime,
/// and do not provide hard real-time preemption guarantees.
pub(crate) trait ParseControl {
    fn check(&mut self) -> ControlFlow<()>;
}

/// Default no-op control hook for unbounded parsing calls.
pub(crate) struct NoDeadline;

impl ParseControl for NoDeadline {
    fn check(&mut self) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }
}

/// Portable monotonic deadline check using `std::time::Instant`.
pub(crate) struct DeadlineInstant(pub(crate) std::time::Instant);

impl ParseControl for DeadlineInstant {
    fn check(&mut self) -> ControlFlow<()> {
        if std::time::Instant::now() >= self.0 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

/// Deterministic callback hook for unit tests and future worker checks.
pub(crate) struct FnControl<F>(pub(crate) F);

impl<F: FnMut() -> ControlFlow<()>> ParseControl for FnControl<F> {
    fn check(&mut self) -> ControlFlow<()> {
        (self.0)()
    }
}

pub(crate) fn parse_sound_list(
    command: &'static str,
    xml: &str,
    limits: &ProtocolLimits,
    control: &mut dyn ParseControl,
) -> Result<SoundList, ProtocolError> {
    match parse_xml_document(command, XmlExpectedRoot::SoundList, xml, limits, control)? {
        ParsedXml::SoundList(list) => Ok(list),
        ParsedXml::CategoryTree(_) | ParsedXml::SingleCategory(_) => unreachable!(),
    }
}

pub(crate) fn parse_category_tree(
    command: &'static str,
    xml: &str,
    limits: &ProtocolLimits,
    control: &mut dyn ParseControl,
) -> Result<Vec<CategoryNode>, ProtocolError> {
    match parse_xml_document(command, XmlExpectedRoot::CategoryTree, xml, limits, control)? {
        ParsedXml::CategoryTree(tree) => Ok(tree),
        ParsedXml::SoundList(_) | ParsedXml::SingleCategory(_) => unreachable!(),
    }
}

pub(crate) fn parse_single_category(
    command: &'static str,
    xml: &str,
    limits: &ProtocolLimits,
    control: &mut dyn ParseControl,
) -> Result<CategoryNode, ProtocolError> {
    match parse_xml_document(
        command,
        XmlExpectedRoot::SingleCategory,
        xml,
        limits,
        control,
    )? {
        ParsedXml::SingleCategory(cat) => Ok(cat),
        ParsedXml::SoundList(_) | ParsedXml::CategoryTree(_) => unreachable!(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum XmlExpectedRoot {
    SoundList,
    CategoryTree,
    SingleCategory,
}

enum ParsedXml {
    SoundList(SoundList),
    CategoryTree(Vec<CategoryNode>),
    SingleCategory(CategoryNode),
}

enum OpenElement {
    SoundlistRoot {
        text_bytes: usize,
    },
    CategoriesRoot {
        text_bytes: usize,
    },
    Category {
        category: CategoryNode,
        text_bytes: usize,
    },
    Sound {
        sound: Sound,
        text_bytes: usize,
    },
}

impl OpenElement {
    fn tag_name(&self) -> &'static str {
        match self {
            Self::SoundlistRoot { .. } => "Soundlist",
            Self::CategoriesRoot { .. } => "Categories",
            Self::Category { .. } => "Category",
            Self::Sound { .. } => "Sound",
        }
    }

    fn text_bytes_mut(&mut self) -> &mut usize {
        match self {
            Self::SoundlistRoot { text_bytes }
            | Self::CategoriesRoot { text_bytes }
            | Self::Category { text_bytes, .. }
            | Self::Sound { text_bytes, .. } => text_bytes,
        }
    }
}

struct ParseCtx<'a> {
    command: &'static str,
    expected_root: XmlExpectedRoot,
    xml_version: XmlVersion,
    limits: &'a ProtocolLimits,
    budget: MemoryBudget,
    control: &'a mut dyn ParseControl,
    events_processed: usize,
}

impl ParseCtx<'_> {
    fn check_deadline(&mut self) -> Result<(), ProtocolError> {
        match self.control.check() {
            ControlFlow::Continue(()) => Ok(()),
            ControlFlow::Break(()) => Err(ProtocolError::DeadlineExceeded {
                command: self.command,
                events_processed: self.events_processed,
            }),
        }
    }
}

fn parse_xml_document(
    command: &'static str,
    expected_root: XmlExpectedRoot,
    xml: &str,
    limits: &ProtocolLimits,
    control: &mut dyn ParseControl,
) -> Result<ParsedXml, ProtocolError> {
    let mut ctx = ParseCtx {
        command,
        expected_root,
        xml_version: XmlVersion::Implicit1_0,
        limits,
        budget: MemoryBudget::new(limits.max_xml_model_bytes),
        control,
        events_processed: 0,
    };
    ctx.check_deadline()?;

    let mut reader = Reader::from_str(xml);
    {
        let cfg = reader.config_mut();
        cfg.check_end_names = true;
        cfg.allow_unmatched_ends = false;
        cfg.allow_dangling_amp = false;
        cfg.check_comments = true;
    }

    let mut open_stack: Vec<OpenElement> = Vec::new();
    let mut sound_list = Vec::new();
    let mut category_tree = Vec::new();
    let mut direct_single_category: Option<CategoryNode> = None;

    let mut element_count = 0usize;
    let mut outside_root_text_bytes = 0usize;
    let mut outside_reference = None;
    let mut seen_decl = false;
    let mut seen_root = false;
    let mut finished_root = false;

    loop {
        ctx.check_deadline()?;
        let event_start = usize::try_from(reader.buffer_position()).ok();

        let event = reader
            .read_event()
            .map_err(|err| map_quick_xml_error(command, err, reader.error_position()))?;
        ctx.events_processed = ctx.events_processed.saturating_add(1);

        // A reference cannot supply prolog/epilog whitespace. Finish charging
        // the fragmented text run first so the cumulative field cap still wins.
        if !matches!(
            event,
            Event::Text(_) | Event::GeneralRef(_) | Event::Comment(_)
        ) && let Some(error) = outside_reference
        {
            return Err(error);
        }

        match event {
            Event::Decl(decl) => {
                if seen_decl
                    || seen_root
                    || finished_root
                    || ctx.events_processed != 1
                    || outside_root_text_bytes != 0
                {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::Syntax,
                        offset: event_start,
                    });
                }
                seen_decl = true;
                ctx.xml_version = validate_xml_decl(&mut ctx, &decl, event_start)?;
            }
            Event::DocType(_) => {
                return Err(ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::DtdNotAllowed,
                    offset: event_start,
                });
            }
            Event::PI(_) => {
                return Err(ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::ProcessingInstructionNotAllowed,
                    offset: event_start,
                });
            }
            Event::Comment(comment) => {
                if comment.len() > limits.max_xml_field_bytes {
                    return Err(ProtocolError::XmlLimitExceeded {
                        command,
                        kind: XmlLimitKind::FieldBytes,
                        limit: limits.max_xml_field_bytes,
                        observed: Some(comment.len()),
                    });
                }
                if !comment.chars().all(is_xml10_char) {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::InvalidCharacterReference,
                        offset: event_start,
                    });
                }
            }
            Event::Text(text) => {
                let len = text.len();
                let cumulative = match open_stack.last_mut() {
                    Some(active) => active.text_bytes_mut(),
                    None => &mut outside_root_text_bytes,
                };
                add_cumulative_text_bytes(command, cumulative, len, limits.max_xml_field_bytes)?;

                if !is_xml_whitespace(text.as_bytes()) {
                    let kind = if finished_root {
                        XmlErrorKind::TrailingContent
                    } else if !seen_root {
                        XmlErrorKind::MissingRoot
                    } else {
                        XmlErrorKind::UnexpectedText
                    };
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind,
                        offset: event_start,
                    });
                }
            }
            Event::CData(cdata) => {
                let len = cdata.len();
                let cumulative = match open_stack.last_mut() {
                    Some(active) => active.text_bytes_mut(),
                    None => &mut outside_root_text_bytes,
                };
                add_cumulative_text_bytes(command, cumulative, len, limits.max_xml_field_bytes)?;
                let kind = if finished_root {
                    XmlErrorKind::TrailingContent
                } else if !seen_root {
                    XmlErrorKind::MissingRoot
                } else {
                    XmlErrorKind::UnexpectedText
                };
                return Err(ProtocolError::InvalidXml {
                    command,
                    kind,
                    offset: event_start,
                });
            }
            Event::GeneralRef(gen_ref) => {
                if gen_ref.len() > limits.max_xml_field_bytes {
                    return Err(ProtocolError::XmlLimitExceeded {
                        command,
                        kind: XmlLimitKind::FieldBytes,
                        limit: limits.max_xml_field_bytes,
                        observed: Some(gen_ref.len()),
                    });
                }
                let (resolved_len, is_ws) = if gen_ref.is_char_ref() {
                    let ch = gen_ref
                        .resolve_char_ref()
                        .map_err(|_| ProtocolError::InvalidXml {
                            command,
                            kind: XmlErrorKind::InvalidCharacterReference,
                            offset: event_start,
                        })?
                        .ok_or(ProtocolError::InvalidXml {
                            command,
                            kind: XmlErrorKind::InvalidCharacterReference,
                            offset: event_start,
                        })?;
                    if !is_xml10_char(ch) {
                        return Err(ProtocolError::InvalidXml {
                            command,
                            kind: XmlErrorKind::InvalidCharacterReference,
                            offset: event_start,
                        });
                    }
                    (ch.len_utf8(), matches!(ch, ' ' | '\t' | '\r' | '\n'))
                } else {
                    let raw_name: &str = gen_ref.as_ref();
                    if !matches!(raw_name, "amp" | "lt" | "gt" | "apos" | "quot") {
                        return Err(ProtocolError::InvalidXml {
                            command,
                            kind: XmlErrorKind::UnsupportedEntity,
                            offset: event_start,
                        });
                    }
                    (1usize, false)
                };

                let cumulative = match open_stack.last_mut() {
                    Some(active) => active.text_bytes_mut(),
                    None => &mut outside_root_text_bytes,
                };
                add_cumulative_text_bytes(
                    command,
                    cumulative,
                    resolved_len,
                    limits.max_xml_field_bytes,
                )?;

                if is_ws && open_stack.is_empty() {
                    outside_reference.get_or_insert(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::Syntax,
                        offset: event_start,
                    });
                }
                if !is_ws {
                    let kind = if finished_root {
                        XmlErrorKind::TrailingContent
                    } else if !seen_root {
                        XmlErrorKind::MissingRoot
                    } else {
                        XmlErrorKind::UnexpectedText
                    };
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind,
                        offset: event_start,
                    });
                }
            }
            Event::Start(start) => {
                if finished_root {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::MultipleRoots,
                        offset: event_start,
                    });
                }
                seen_root = true;

                let next_depth = open_stack.len().saturating_add(1);
                check_element_and_depth(command, &mut element_count, next_depth, limits)?;

                ctx.budget.reserve_vec_push(&mut open_stack, command)?;
                let elem = open_element_for_tag(
                    &mut ctx,
                    &open_stack,
                    &category_tree,
                    &start,
                    event_start,
                )?;
                open_stack.push(elem);
            }
            Event::Empty(empty) => {
                if finished_root {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::MultipleRoots,
                        offset: event_start,
                    });
                }
                seen_root = true;

                let next_depth = open_stack.len().saturating_add(1);
                check_element_and_depth(command, &mut element_count, next_depth, limits)?;

                let elem = open_element_for_tag(
                    &mut ctx,
                    &open_stack,
                    &category_tree,
                    &empty,
                    event_start,
                )?;

                commit_completed_element(
                    command,
                    elem,
                    &mut open_stack,
                    &mut sound_list,
                    &mut category_tree,
                    &mut direct_single_category,
                    &mut finished_root,
                    &mut ctx.budget,
                )?;
            }
            Event::End(end) => {
                let Some(popped) = open_stack.pop() else {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::MismatchedEndTag,
                        offset: event_start,
                    });
                };
                if popped.tag_name() != end.name().as_ref() {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::MismatchedEndTag,
                        offset: event_start,
                    });
                }
                commit_completed_element(
                    command,
                    popped,
                    &mut open_stack,
                    &mut sound_list,
                    &mut category_tree,
                    &mut direct_single_category,
                    &mut finished_root,
                    &mut ctx.budget,
                )?;
            }
            Event::Eof => {
                if !seen_root {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::MissingRoot,
                        offset: event_start,
                    });
                }
                if !open_stack.is_empty() || !finished_root {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::MismatchedEndTag,
                        offset: event_start,
                    });
                }
                break;
            }
        }
    }

    match expected_root {
        XmlExpectedRoot::SoundList => Ok(ParsedXml::SoundList(SoundList::from_parsed(sound_list))),
        XmlExpectedRoot::CategoryTree => Ok(ParsedXml::CategoryTree(category_tree)),
        XmlExpectedRoot::SingleCategory => {
            if let Some(cat) = direct_single_category {
                Ok(ParsedXml::SingleCategory(cat))
            } else if category_tree.len() == 1 {
                Ok(ParsedXml::SingleCategory(
                    category_tree.pop().expect("len == 1 checked"),
                ))
            } else {
                Err(ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::UnexpectedCategoryCount,
                    offset: None,
                })
            }
        }
    }
}

fn validate_xml_decl(
    ctx: &mut ParseCtx<'_>,
    decl: &quick_xml::events::BytesDecl<'_>,
    offset: Option<usize>,
) -> Result<XmlVersion, ProtocolError> {
    let command = ctx.command;
    let raw: &str = decl.as_ref();
    if !raw.starts_with("xml") {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::Syntax,
            offset,
        });
    }
    let after_xml = &raw[3..];
    if !after_xml.is_empty() && !matches!(after_xml.as_bytes()[0], b' ' | b'\t' | b'\r' | b'\n') {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::Syntax,
            offset,
        });
    }

    let mut attrs = Attributes::new(raw, 3);
    attrs.with_checks(true);

    let mut attr_count = 0usize;
    let mut seen_version = false;
    let mut seen_encoding = false;
    let mut seen_standalone = false;

    for attr_res in attrs {
        ctx.check_deadline()?;
        let attr = attr_res.map_err(|err| map_attr_error(command, err, offset))?;
        let key: &str = attr.key.as_ref();
        attr_count = check_attr_count_and_key(command, attr_count, raw, key, ctx.limits, offset)?;

        let raw_len = attr.value.len();
        if attr.value.contains('&') {
            return Err(ProtocolError::InvalidXml {
                command,
                kind: XmlErrorKind::Syntax,
                offset,
            });
        }
        let decoded = decode_attr_bounded(
            ctx,
            &attr,
            ctx.limits.max_xml_field_bytes,
            XmlLimitKind::FieldBytes,
            offset,
        )?;
        let val = decoded.as_ref();

        match key {
            "version" if !seen_version && !seen_encoding && !seen_standalone => {
                if val != "1.0" {
                    drop(decoded);
                    ctx.budget.release(raw_len);
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::Syntax,
                        offset,
                    });
                }
                seen_version = true;
            }
            "encoding" if seen_version && !seen_encoding && !seen_standalone => {
                if !val.eq_ignore_ascii_case("utf-8") {
                    drop(decoded);
                    ctx.budget.release(raw_len);
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::UnsupportedEncoding,
                        offset,
                    });
                }
                seen_encoding = true;
            }
            "standalone" if seen_version && !seen_standalone => {
                if !matches!(val, "yes" | "no") {
                    drop(decoded);
                    ctx.budget.release(raw_len);
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::Syntax,
                        offset,
                    });
                }
                seen_standalone = true;
            }
            _ => {
                drop(decoded);
                ctx.budget.release(raw_len);
                return Err(ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::Syntax,
                    offset,
                });
            }
        }

        drop(decoded);
        ctx.budget.release(raw_len);
    }

    if !seen_version {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::Syntax,
            offset,
        });
    }

    Ok(XmlVersion::Explicit1_0)
}

fn check_element_and_depth(
    command: &'static str,
    element_count: &mut usize,
    depth: usize,
    limits: &ProtocolLimits,
) -> Result<(), ProtocolError> {
    if depth > limits.max_xml_depth {
        return Err(ProtocolError::XmlLimitExceeded {
            command,
            kind: XmlLimitKind::Depth,
            limit: limits.max_xml_depth,
            observed: Some(depth),
        });
    }
    let next_count = element_count
        .checked_add(1)
        .ok_or(ProtocolError::XmlLimitExceeded {
            command,
            kind: XmlLimitKind::ElementCount,
            limit: limits.max_xml_elements,
            observed: None,
        })?;
    if next_count > limits.max_xml_elements {
        return Err(ProtocolError::XmlLimitExceeded {
            command,
            kind: XmlLimitKind::ElementCount,
            limit: limits.max_xml_elements,
            observed: Some(next_count),
        });
    }
    *element_count = next_count;
    Ok(())
}

fn add_cumulative_text_bytes(
    command: &'static str,
    cumulative: &mut usize,
    added: usize,
    limit: usize,
) -> Result<(), ProtocolError> {
    let next = cumulative
        .checked_add(added)
        .ok_or(ProtocolError::XmlLimitExceeded {
            command,
            kind: XmlLimitKind::FieldBytes,
            limit,
            observed: None,
        })?;
    if next > limit {
        return Err(ProtocolError::XmlLimitExceeded {
            command,
            kind: XmlLimitKind::FieldBytes,
            limit,
            observed: Some(next),
        });
    }
    *cumulative = next;
    Ok(())
}

fn open_element_for_tag(
    ctx: &mut ParseCtx<'_>,
    open_stack: &[OpenElement],
    category_tree: &[CategoryNode],
    tag: &quick_xml::events::BytesStart<'_>,
    offset: Option<usize>,
) -> Result<OpenElement, ProtocolError> {
    let command = ctx.command;
    let name = tag.name();
    let tag_name: &str = name.as_ref();

    match open_stack.last() {
        None => match (ctx.expected_root, tag_name) {
            (XmlExpectedRoot::SoundList, "Soundlist") => {
                validate_container_attributes(ctx, tag.attributes_raw(), offset)?;
                Ok(OpenElement::SoundlistRoot { text_bytes: 0 })
            }
            (XmlExpectedRoot::CategoryTree, "Categories")
            | (XmlExpectedRoot::SingleCategory, "Categories") => {
                validate_container_attributes(ctx, tag.attributes_raw(), offset)?;
                Ok(OpenElement::CategoriesRoot { text_bytes: 0 })
            }
            (XmlExpectedRoot::SingleCategory, "Category") => {
                let category = parse_category_attributes(ctx, tag.attributes_raw(), offset)?;
                Ok(OpenElement::Category {
                    category,
                    text_bytes: 0,
                })
            }
            _ => Err(ProtocolError::InvalidXml {
                command,
                kind: XmlErrorKind::UnexpectedElement,
                offset,
            }),
        },
        Some(OpenElement::SoundlistRoot { .. }) => {
            if tag_name == "Sound" {
                let sound = parse_sound_attributes(ctx, tag.attributes_raw(), offset)?;
                Ok(OpenElement::Sound {
                    sound,
                    text_bytes: 0,
                })
            } else {
                Err(ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::UnexpectedElement,
                    offset,
                })
            }
        }
        Some(OpenElement::CategoriesRoot { .. }) => {
            if tag_name == "Category" {
                if ctx.expected_root == XmlExpectedRoot::SingleCategory && !category_tree.is_empty()
                {
                    return Err(ProtocolError::InvalidXml {
                        command,
                        kind: XmlErrorKind::UnexpectedCategoryCount,
                        offset,
                    });
                }
                let category = parse_category_attributes(ctx, tag.attributes_raw(), offset)?;
                Ok(OpenElement::Category {
                    category,
                    text_bytes: 0,
                })
            } else {
                Err(ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::UnexpectedElement,
                    offset,
                })
            }
        }
        Some(OpenElement::Category { .. }) => match tag_name {
            "Category" => {
                let category = parse_category_attributes(ctx, tag.attributes_raw(), offset)?;
                Ok(OpenElement::Category {
                    category,
                    text_bytes: 0,
                })
            }
            "Sound" => {
                let sound = parse_sound_attributes(ctx, tag.attributes_raw(), offset)?;
                Ok(OpenElement::Sound {
                    sound,
                    text_bytes: 0,
                })
            }
            _ => Err(ProtocolError::InvalidXml {
                command,
                kind: XmlErrorKind::UnexpectedElement,
                offset,
            }),
        },
        Some(OpenElement::Sound { .. }) => Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::UnexpectedElement,
            offset,
        }),
    }
}

#[allow(clippy::too_many_arguments)]
fn commit_completed_element(
    command: &'static str,
    elem: OpenElement,
    open_stack: &mut [OpenElement],
    sound_list: &mut Vec<Sound>,
    category_tree: &mut Vec<CategoryNode>,
    direct_single_category: &mut Option<CategoryNode>,
    finished_root: &mut bool,
    budget: &mut MemoryBudget,
) -> Result<(), ProtocolError> {
    match elem {
        OpenElement::SoundlistRoot { .. } | OpenElement::CategoriesRoot { .. } => {
            *finished_root = true;
        }
        OpenElement::Sound { sound, .. } => match open_stack.last_mut() {
            Some(OpenElement::SoundlistRoot { .. }) => {
                budget.reserve_vec_push(sound_list, command)?;
                sound_list.push(sound);
            }
            Some(OpenElement::Category { category, .. }) => {
                // Direct Sound children establish presence. No children do
                // not establish an empty collection under the current grammar.
                let sounds = category.sounds.get_or_insert_with(Vec::new);
                budget.reserve_vec_push(sounds, command)?;
                sounds.push(sound);
            }
            _ => unreachable!("parent verified at element start"),
        },
        OpenElement::Category { category, .. } => match open_stack.last_mut() {
            None => {
                budget.reserve(size_of::<CategoryNode>(), command)?;
                *direct_single_category = Some(category);
                *finished_root = true;
            }
            Some(OpenElement::CategoriesRoot { .. }) => {
                budget.reserve_vec_push(category_tree, command)?;
                category_tree.push(category);
            }
            Some(OpenElement::Category {
                category: parent, ..
            }) => {
                budget.reserve_vec_push(&mut parent.subcategories, command)?;
                parent.subcategories.push(category);
            }
            _ => unreachable!("parent verified at element start"),
        },
    }
    Ok(())
}

fn validate_container_attributes(
    ctx: &mut ParseCtx<'_>,
    raw: &str,
    offset: Option<usize>,
) -> Result<(), ProtocolError> {
    let mut attrs = Attributes::new(raw, 0);
    attrs.with_checks(true);
    let mut attr_count = 0usize;
    for attr_res in attrs {
        ctx.check_deadline()?;
        let attr = attr_res.map_err(|err| map_attr_error(ctx.command, err, offset))?;
        attr_count = check_attr_count_and_key(
            ctx.command,
            attr_count,
            raw,
            attr.key.as_ref(),
            ctx.limits,
            offset,
        )?;
        let raw_len = attr.value.len();
        let decoded = decode_attr_bounded(
            ctx,
            &attr,
            ctx.limits.max_xml_field_bytes,
            XmlLimitKind::FieldBytes,
            offset,
        )?;
        // Container attributes are currently unknown/unmodeled; release temporary decode reservation.
        drop(decoded);
        ctx.budget.release(raw_len);
    }
    Ok(())
}

fn parse_sound_attributes(
    ctx: &mut ParseCtx<'_>,
    raw: &str,
    offset: Option<usize>,
) -> Result<Sound, ProtocolError> {
    let command = ctx.command;
    let mut attrs = Attributes::new(raw, 0);
    attrs.with_checks(true);
    let mut attr_count = 0usize;
    let mut index: Option<SoundIndex> = None;
    let mut url: Option<String> = None;
    let mut artist: Option<String> = None;
    let mut title: Option<String> = None;
    let mut duration: Option<String> = None;
    let mut added_on: Option<String> = None;
    let mut color: Option<String> = None;
    let mut tag: Option<String> = None;
    let mut last_played_on: Option<String> = None;
    let mut play_count: Option<u64> = None;

    for attr_res in attrs {
        ctx.check_deadline()?;
        let attr = attr_res.map_err(|err| map_attr_error(command, err, offset))?;
        let key: &str = attr.key.as_ref();
        attr_count = check_attr_count_and_key(command, attr_count, raw, key, ctx.limits, offset)?;

        let raw_len = attr.value.len();
        let decoded = decode_attr_bounded(
            ctx,
            &attr,
            ctx.limits.max_xml_field_bytes,
            XmlLimitKind::FieldBytes,
            offset,
        )?;

        match key {
            "index" => {
                let val = parse_strict_i32_attr(&decoded, command, offset)?;
                let idx = SoundIndex::new(val).map_err(|_| ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::InvalidAttributeValue,
                    offset,
                })?;
                index = Some(idx);
                drop(decoded);
                ctx.budget.release(raw_len);
            }
            "playCount" => {
                let count = parse_strict_u64_attr(&decoded, command, offset)?;
                play_count = Some(count);
                drop(decoded);
                ctx.budget.release(raw_len);
            }
            "url" => {
                url = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "artist" => {
                artist = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "title" => {
                title = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "duration" => {
                duration = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "addedOn" => {
                added_on = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "color" => {
                color = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "tag" => {
                tag = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "lastPlayedOn" => {
                last_played_on = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            _ => {
                // Unknown future attribute: bounded in length/count and ignored pending P10.
                drop(decoded);
                ctx.budget.release(raw_len);
            }
        }
    }

    let index = index.ok_or(ProtocolError::InvalidXml {
        command,
        kind: XmlErrorKind::MissingRequiredAttribute,
        offset,
    })?;

    Ok(Sound::from_parts(SoundParts {
        index,
        url,
        artist,
        title,
        duration,
        added_on,
        color,
        tag,
        last_played_on,
        play_count,
    }))
}

fn parse_category_attributes(
    ctx: &mut ParseCtx<'_>,
    raw: &str,
    offset: Option<usize>,
) -> Result<CategoryNode, ProtocolError> {
    let command = ctx.command;
    let mut attrs = Attributes::new(raw, 0);
    attrs.with_checks(true);
    let mut attr_count = 0usize;
    let mut index: Option<CategoryIndex> = None;
    let mut name: Option<String> = None;
    let mut category_type: Option<i32> = None;
    let mut hidden: Option<bool> = None;
    let mut icon: Option<String> = None;

    for attr_res in attrs {
        ctx.check_deadline()?;
        let attr = attr_res.map_err(|err| map_attr_error(command, err, offset))?;
        let key: &str = attr.key.as_ref();
        attr_count = check_attr_count_and_key(command, attr_count, raw, key, ctx.limits, offset)?;

        let (field_limit, limit_kind) = if key == "icon" {
            (ctx.limits.max_xml_icon_bytes, XmlLimitKind::IconBytes)
        } else {
            (ctx.limits.max_xml_field_bytes, XmlLimitKind::FieldBytes)
        };

        let raw_len = attr.value.len();
        let decoded = decode_attr_bounded(ctx, &attr, field_limit, limit_kind, offset)?;

        match key {
            "index" => {
                let val = parse_strict_i32_attr(&decoded, command, offset)?;
                let idx = CategoryIndex::new(val).map_err(|_| ProtocolError::InvalidXml {
                    command,
                    kind: XmlErrorKind::InvalidAttributeValue,
                    offset,
                })?;
                index = Some(idx);
                drop(decoded);
                ctx.budget.release(raw_len);
            }
            "type" => {
                let val = parse_strict_i32_attr(&decoded, command, offset)?;
                category_type = Some(val);
                drop(decoded);
                ctx.budget.release(raw_len);
            }
            "hidden" => {
                let val = match decoded.as_ref() {
                    "true" | "1" => true,
                    "false" | "0" => false,
                    _ => {
                        return Err(ProtocolError::InvalidXml {
                            command,
                            kind: XmlErrorKind::InvalidAttributeValue,
                            offset,
                        });
                    }
                };
                hidden = Some(val);
                drop(decoded);
                ctx.budget.release(raw_len);
            }
            "name" => {
                name = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            "icon" => {
                icon = Some(ctx.budget.commit_cow_string(decoded, raw_len, command)?);
            }
            _ => {
                drop(decoded);
                ctx.budget.release(raw_len);
            }
        }
    }

    let index = index.ok_or(ProtocolError::InvalidXml {
        command,
        kind: XmlErrorKind::MissingRequiredAttribute,
        offset,
    })?;

    Ok(CategoryNode {
        index,
        name,
        category_type,
        hidden,
        icon,
        sounds: None,
        subcategories: Vec::new(),
    })
}

fn check_attr_count_and_key(
    command: &'static str,
    attr_count: usize,
    raw: &str,
    key: &str,
    limits: &ProtocolLimits,
    offset: Option<usize>,
) -> Result<usize, ProtocolError> {
    let next = attr_count.saturating_add(1);
    if next > limits.max_xml_attributes {
        return Err(ProtocolError::XmlLimitExceeded {
            command,
            kind: XmlLimitKind::AttributeCount,
            limit: limits.max_xml_attributes,
            observed: Some(next),
        });
    }
    if key.len() > limits.max_xml_field_bytes {
        return Err(ProtocolError::XmlLimitExceeded {
            command,
            kind: XmlLimitKind::FieldBytes,
            limit: limits.max_xml_field_bytes,
            observed: Some(key.len()),
        });
    }
    // quick-xml borrows each key from the same input passed to Attributes::new.
    // Check the one byte before that key instead of rescanning the whole tag.
    // Only a checked slice lookup reads data. Fail closed on an unrelated key.
    let separator = key
        .as_ptr()
        .addr()
        .checked_sub(raw.as_ptr().addr())
        .filter(|&start| start <= raw.len().saturating_sub(key.len()))
        .and_then(|start| start.checked_sub(1))
        .and_then(|i| raw.as_bytes().get(i));
    if !matches!(separator, Some(b' ' | b'\t' | b'\r' | b'\n')) || !is_valid_xml_name(key) {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::Syntax,
            offset,
        });
    }
    Ok(next)
}

fn is_valid_xml_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    is_xml_name_start_char(first) && chars.all(is_xml_name_char)
}

const fn is_xml_name_start_char(ch: char) -> bool {
    let c = ch as u32;
    matches!(
        c,
        0x3A
            | 0x41..=0x5A
            | 0x5F
            | 0x61..=0x7A
            | 0xC0..=0xD6
            | 0xD8..=0xF6
            | 0xF8..=0x2FF
            | 0x370..=0x37D
            | 0x37F..=0x1FFF
            | 0x200C..=0x200D
            | 0x2070..=0x218F
            | 0x2C00..=0x2FEF
            | 0x3001..=0xD7FF
            | 0xF900..=0xFDCF
            | 0xFDF0..=0xFFFD
            | 0x1_0000..=0xE_FFFF
    )
}

const fn is_xml_name_char(ch: char) -> bool {
    if is_xml_name_start_char(ch) {
        return true;
    }
    let c = ch as u32;
    matches!(
        c,
        0x2D | 0x2E | 0x30..=0x39 | 0xB7 | 0x0300..=0x036F | 0x203F..=0x2040
    )
}

fn decode_attr_bounded<'a>(
    ctx: &mut ParseCtx<'_>,
    attr: &quick_xml::events::attributes::Attribute<'a>,
    field_limit: usize,
    limit_kind: XmlLimitKind,
    offset: Option<usize>,
) -> Result<std::borrow::Cow<'a, str>, ProtocolError> {
    let command = ctx.command;
    let raw_len = attr.value.len();
    if raw_len > field_limit {
        return Err(ProtocolError::XmlLimitExceeded {
            command,
            kind: limit_kind,
            limit: field_limit,
            observed: Some(raw_len),
        });
    }

    // An escaped less-than sign is legal. Check the bounded raw bytes before
    // normalization would lose that distinction, even for unmodeled attributes.
    if attr.value.as_bytes().contains(&b'<') {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::Syntax,
            offset,
        });
    }

    // Charge before normalization. Feature unification can enable quick-xml's
    // HTML entities downstream, so explicitly restrict names to XML.
    ctx.budget.reserve(raw_len, command)?;

    let decoded =
        match attr.normalized_value_with(ctx.xml_version, 1, quick_xml::escape::resolve_xml_entity)
        {
            Ok(val) => val,
            Err(err) => {
                ctx.budget.release(raw_len);
                return Err(map_quick_xml_error(
                    command,
                    err,
                    offset.unwrap_or(0) as u64,
                ));
            }
        };

    if decoded.len() > field_limit {
        ctx.budget.release(raw_len);
        return Err(ProtocolError::XmlLimitExceeded {
            command,
            kind: limit_kind,
            limit: field_limit,
            observed: Some(decoded.len()),
        });
    }

    if !decoded.chars().all(is_xml10_char) {
        ctx.budget.release(raw_len);
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::InvalidCharacterReference,
            offset,
        });
    }

    Ok(decoded)
}

fn parse_strict_i32_attr(
    value: &str,
    command: &'static str,
    offset: Option<usize>,
) -> Result<i32, ProtocolError> {
    if value.is_empty() || value.starts_with('+') {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::InvalidAttributeValue,
            offset,
        });
    }
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::InvalidAttributeValue,
            offset,
        });
    }
    value.parse::<i32>().map_err(|_| ProtocolError::InvalidXml {
        command,
        kind: XmlErrorKind::InvalidAttributeValue,
        offset,
    })
}

fn parse_strict_u64_attr(
    value: &str,
    command: &'static str,
    offset: Option<usize>,
) -> Result<u64, ProtocolError> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ProtocolError::InvalidXml {
            command,
            kind: XmlErrorKind::InvalidAttributeValue,
            offset,
        });
    }
    value.parse::<u64>().map_err(|_| ProtocolError::InvalidXml {
        command,
        kind: XmlErrorKind::InvalidAttributeValue,
        offset,
    })
}

fn is_xml_whitespace(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

const fn is_xml10_char(ch: char) -> bool {
    let code = ch as u32;
    matches!(
        code,
        0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10_FFFF
    )
}

fn map_attr_error(command: &'static str, err: AttrError, offset: Option<usize>) -> ProtocolError {
    let kind = match err {
        AttrError::Duplicated(_, _) => XmlErrorKind::DuplicateAttribute,
        AttrError::ExpectedEq(_)
        | AttrError::ExpectedValue(_)
        | AttrError::UnquotedValue(_)
        | AttrError::ExpectedQuote(_, _) => XmlErrorKind::Syntax,
    };
    ProtocolError::InvalidXml {
        command,
        kind,
        offset,
    }
}

fn map_quick_xml_error(
    command: &'static str,
    err: quick_xml::Error,
    raw_offset: u64,
) -> ProtocolError {
    let offset = usize::try_from(raw_offset).ok();
    match err {
        quick_xml::Error::InvalidAttr(attr_err) => map_attr_error(command, attr_err, offset),
        quick_xml::Error::Escape(esc_err) => {
            let kind = match esc_err {
                EscapeError::UnrecognizedEntity(_, _) => XmlErrorKind::UnsupportedEntity,
                EscapeError::InvalidCharRef(_) => XmlErrorKind::InvalidCharacterReference,
                _ => XmlErrorKind::Syntax,
            };
            ProtocolError::InvalidXml {
                command,
                kind,
                offset,
            }
        }
        quick_xml::Error::IllFormed(ill) => {
            let kind = match ill {
                quick_xml::errors::IllFormedError::MismatchedEndTag { .. }
                | quick_xml::errors::IllFormedError::MissingEndTag(_)
                | quick_xml::errors::IllFormedError::UnmatchedEndTag(_) => {
                    XmlErrorKind::MismatchedEndTag
                }
                _ => XmlErrorKind::Syntax,
            };
            ProtocolError::InvalidXml {
                command,
                kind,
                offset,
            }
        }
        quick_xml::Error::Encoding(_) => ProtocolError::InvalidEncoding {
            command,
            valid_up_to: offset.unwrap_or(0),
        },
        quick_xml::Error::Io(_) | quick_xml::Error::Syntax(_) | quick_xml::Error::Namespace(_) => {
            ProtocolError::InvalidXml {
                command,
                kind: XmlErrorKind::Syntax,
                offset,
            }
        }
    }
}

mod alloc_helper {
    use core::mem::size_of;
    use std::borrow::Cow;

    use crate::error::{ProtocolError, XmlLimitKind};

    pub(super) struct MemoryBudget {
        used_bytes: usize,
        limit_bytes: usize,
    }

    impl MemoryBudget {
        pub(super) const fn new(limit_bytes: usize) -> Self {
            Self {
                used_bytes: 0,
                limit_bytes,
            }
        }

        pub(super) const fn remaining(&self) -> usize {
            self.limit_bytes.saturating_sub(self.used_bytes)
        }

        pub(super) fn reserve(
            &mut self,
            bytes: usize,
            command: &'static str,
        ) -> Result<(), ProtocolError> {
            let next =
                self.used_bytes
                    .checked_add(bytes)
                    .ok_or(ProtocolError::XmlLimitExceeded {
                        command,
                        kind: XmlLimitKind::ModelBytes,
                        limit: self.limit_bytes,
                        observed: None,
                    })?;
            if next > self.limit_bytes {
                return Err(ProtocolError::XmlLimitExceeded {
                    command,
                    kind: XmlLimitKind::ModelBytes,
                    limit: self.limit_bytes,
                    observed: Some(next),
                });
            }
            self.used_bytes = next;
            Ok(())
        }

        pub(super) fn release(&mut self, bytes: usize) {
            self.used_bytes = self.used_bytes.saturating_sub(bytes);
        }

        pub(super) fn commit_cow_string(
            &mut self,
            cow: Cow<'_, str>,
            reserved: usize,
            command: &'static str,
        ) -> Result<String, ProtocolError> {
            match cow {
                Cow::Borrowed(s) => {
                    let needed = s.len();
                    if needed > reserved {
                        self.reserve(needed - reserved, command)?;
                    } else {
                        self.release(reserved - needed);
                    }
                    let mut owned = String::new();
                    if owned.try_reserve_exact(needed).is_err() {
                        self.release(needed);
                        return Err(ProtocolError::XmlLimitExceeded {
                            command,
                            kind: XmlLimitKind::ModelBytes,
                            limit: self.limit_bytes,
                            observed: Some(self.used_bytes.saturating_add(needed)),
                        });
                    }
                    owned.push_str(s);
                    let cap = owned.capacity();
                    if cap > needed {
                        let extra = cap - needed;
                        if let Err(err) = self.reserve(extra, command) {
                            drop(owned);
                            self.release(needed);
                            return Err(err);
                        }
                    }
                    Ok(owned)
                }
                Cow::Owned(owned) => {
                    let cap = owned.capacity();
                    if cap > reserved {
                        if let Err(err) = self.reserve(cap - reserved, command) {
                            drop(owned);
                            self.release(reserved);
                            return Err(err);
                        }
                    } else {
                        self.release(reserved - cap);
                    }
                    Ok(owned)
                }
            }
        }

        pub(super) fn reserve_vec_push<T>(
            &mut self,
            vec: &mut Vec<T>,
            command: &'static str,
        ) -> Result<(), ProtocolError> {
            if vec.len() < vec.capacity() {
                return Ok(());
            }

            let elem_size = size_of::<T>().max(1);
            let old_cap = vec.capacity();
            let max_extra_slots = self.remaining() / elem_size;
            if max_extra_slots == 0 {
                return Err(ProtocolError::XmlLimitExceeded {
                    command,
                    kind: XmlLimitKind::ModelBytes,
                    limit: self.limit_bytes,
                    observed: Some(self.used_bytes.saturating_add(elem_size)),
                });
            }

            let desired_extra = old_cap.max(1).min(max_extra_slots);
            let planned_bytes =
                desired_extra
                    .checked_mul(elem_size)
                    .ok_or(ProtocolError::XmlLimitExceeded {
                        command,
                        kind: XmlLimitKind::ModelBytes,
                        limit: self.limit_bytes,
                        observed: None,
                    })?;

            self.reserve(planned_bytes, command)?;
            if vec.try_reserve_exact(desired_extra).is_err() {
                self.release(planned_bytes);
                return Err(ProtocolError::XmlLimitExceeded {
                    command,
                    kind: XmlLimitKind::ModelBytes,
                    limit: self.limit_bytes,
                    observed: Some(self.used_bytes.saturating_add(planned_bytes)),
                });
            }

            let actual_extra = vec.capacity().saturating_sub(old_cap);
            let actual_bytes = actual_extra.saturating_mul(elem_size);
            if actual_bytes > planned_bytes {
                self.reserve(actual_bytes - planned_bytes, command)?;
            } else {
                self.release(planned_bytes - actual_bytes);
            }
            Ok(())
        }
    }
}
