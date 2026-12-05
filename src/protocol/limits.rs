//! Configurable and provisional protocol resource budgets.

use crate::error::InputError;

/// Provisional SDK engineering limits applied to encoding and response parsing.
///
/// Defaults reflect the budgets documented in `CONNECTION_LIFECYCLE.md` and
/// `ARCHITECTURE.md` pending Windows protocol probes (P04, P06, P10).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ProtocolLimits {
    pub(crate) max_request_bytes: usize,
    pub(crate) max_response_bytes: usize,
    pub(crate) max_xml_depth: usize,
    pub(crate) max_xml_elements: usize,
    pub(crate) max_xml_attributes: usize,
    pub(crate) max_xml_field_bytes: usize,
    pub(crate) max_xml_icon_bytes: usize,
    pub(crate) max_xml_model_bytes: usize,
}

impl ProtocolLimits {
    pub(crate) const DEFAULT_MAX_REQUEST_BYTES: usize = 64 * 1024;
    pub(crate) const DEFAULT_MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
    pub(crate) const DEFAULT_MAX_XML_DEPTH: usize = 64;
    pub(crate) const DEFAULT_MAX_XML_ELEMENTS: usize = 100_000;
    pub(crate) const DEFAULT_MAX_XML_ATTRIBUTES: usize = 32;
    pub(crate) const DEFAULT_MAX_XML_FIELD_BYTES: usize = 64 * 1024;
    pub(crate) const DEFAULT_MAX_XML_ICON_BYTES: usize = 2 * 1024 * 1024;
    pub(crate) const DEFAULT_MAX_XML_MODEL_BYTES: usize = 32 * 1024 * 1024;

    pub(crate) const fn default_provisional() -> Self {
        Self {
            max_request_bytes: Self::DEFAULT_MAX_REQUEST_BYTES,
            max_response_bytes: Self::DEFAULT_MAX_RESPONSE_BYTES,
            max_xml_depth: Self::DEFAULT_MAX_XML_DEPTH,
            max_xml_elements: Self::DEFAULT_MAX_XML_ELEMENTS,
            max_xml_attributes: Self::DEFAULT_MAX_XML_ATTRIBUTES,
            max_xml_field_bytes: Self::DEFAULT_MAX_XML_FIELD_BYTES,
            max_xml_icon_bytes: Self::DEFAULT_MAX_XML_ICON_BYTES,
            max_xml_model_bytes: Self::DEFAULT_MAX_XML_MODEL_BYTES,
        }
    }

    pub(crate) const fn validate(self) -> Result<Self, InputError> {
        if self.max_request_bytes == 0 {
            return Err(InputError::NumericRange {
                expected: ">= 1",
                command: None,
                parameter: "max_request_bytes",
            });
        }
        if self.max_response_bytes == 0 {
            return Err(InputError::NumericRange {
                expected: ">= 1",
                command: None,
                parameter: "max_response_bytes",
            });
        }
        if self.max_xml_depth == 0 {
            return Err(InputError::NumericRange {
                expected: ">= 1",
                command: None,
                parameter: "max_xml_depth",
            });
        }
        if self.max_xml_elements == 0 {
            return Err(InputError::NumericRange {
                expected: ">= 1",
                command: None,
                parameter: "max_xml_elements",
            });
        }
        if self.max_xml_attributes == 0 {
            return Err(InputError::NumericRange {
                expected: ">= 1",
                command: None,
                parameter: "max_xml_attributes",
            });
        }
        if self.max_xml_field_bytes == 0 {
            return Err(InputError::NumericRange {
                expected: ">= 1",
                command: None,
                parameter: "max_xml_field_bytes",
            });
        }
        if self.max_xml_icon_bytes < self.max_xml_field_bytes {
            return Err(InputError::NumericRange {
                expected: ">= max_xml_field_bytes",
                command: None,
                parameter: "max_xml_icon_bytes",
            });
        }
        if self.max_xml_model_bytes == 0 {
            return Err(InputError::NumericRange {
                expected: ">= 1",
                command: None,
                parameter: "max_xml_model_bytes",
            });
        }
        Ok(self)
    }
}

impl Default for ProtocolLimits {
    fn default() -> Self {
        Self::default_provisional()
    }
}
