//! Stable diagnostic codes.
//!
//! Codes are never reused. A code identifies a category of error or warning and
//! remains stable across compiler versions.

use std::fmt;

/// A stable diagnostic code such as `E0301`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DiagnosticCode(&'static str);

impl DiagnosticCode {
    /// Creates a code from a static string.
    ///
    /// The caller is responsible for using a code from the documented catalog.
    #[must_use]
    pub const fn new(code: &'static str) -> Self {
        Self(code)
    }

    /// Returns the code as a string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for DiagnosticCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

macro_rules! define_codes {
    ($( $name:ident = $code:literal ),* $(,)?) => {
        $(
            #[doc = concat!("Código de diagnóstico `", $code, "`.")]
            pub const $name: DiagnosticCode = DiagnosticCode::new($code);
        )*
    };
}

/// Catalog of stable diagnostic codes.
pub mod codes {
    use super::DiagnosticCode;

    define_codes! {
        E0001_INVALID_CHARACTER = "E0001",
        E0002_INVALID_INDENTATION = "E0002",
        E0003_UNTERMINATED_STRING = "E0003",
        E0004_INVALID_ESCAPE = "E0004",
        E0005_INVALID_NUMBER = "E0005",
        E0006_MIXED_INDENTATION = "E0006",
        E0007_INVALID_LINE_ENDING = "E0007",
        E0008_INVALID_TOKEN = "E0008",

        E1001_UNEXPECTED_TOKEN = "E1001",
        E1002_EXPECTED_TOKEN = "E1002",
        E1003_INVALID_SYNTAX = "E1003",
        E1004_INVALID_TYPE_ANNOTATION = "E1004",
        E1005_EXPECTED_TYPE_ANNOTATION = "E1005",
        E1006_INVALID_ASSIGNMENT_TARGET = "E1006",
        E1007_UNSUPPORTED_FEATURE = "E1007",

        E2001_UNDEFINED_NAME = "E2001",
        E2002_DUPLICATE_DEFINITION = "E2002",
        E2003_UNBOUND_VARIABLE = "E2003",
        E2004_BREAK_OUTSIDE_LOOP = "E2004",
        E2005_CONTINUE_OUTSIDE_LOOP = "E2005",
        E2006_RETURN_OUTSIDE_FUNCTION = "E2006",
        E2007_MISSING_RETURN = "E2007",
        E2008_INVALID_SCOPE = "E2008",
        E2009_MODULE_NOT_FOUND = "E2009",
        E2010_CIRCULAR_IMPORT = "E2010",
        E2011_PRIVATE_SYMBOL = "E2011",
        E2012_DEPENDENCY_ERROR = "E2012",
        E2013_UNINITIALIZED_FIELD = "E2013",

        E0301_TYPE_MISMATCH_ASSIGNMENT = "E0301",
        E0302_TYPE_MISMATCH_ARGUMENT = "E0302",
        E0303_TYPE_MISMATCH_RETURN = "E0303",
        E0304_INVALID_OPERATION = "E0304",
        E0305_NON_BOOL_CONDITION = "E0305",
        E0306_UNKNOWN_TYPE = "E0306",
        E0307_INVALID_CONVERSION = "E0307",
        E0308_NOT_CALLABLE = "E0308",
        E0309_WRONG_ARITY = "E0309",
        E0311_INVALID_NONE_USE = "E0311",
        E0312_LIST_ELEMENT_MISMATCH = "E0312",
        E0313_TUPLE_MISMATCH = "E0313",
        E0314_INVALID_INDEX = "E0314",
        E0315_EMPTY_LIST_TYPE = "E0315",
        E0316_NOT_ITERABLE = "E0316",
        E0317_INVALID_COMPARISON = "E0317",
        E0318_UNKNOWN_MEMBER = "E0318",
        E0319_INVALID_SELF = "E0319",
        E0320_MISSING_TYPE_ANNOTATION = "E0320",

        E4001_INVALID_IR = "E4001",
        E4002_IR_VERIFICATION_FAILED = "E4002",
        E4003_MALFORMED_BLOCK = "E4003",

        E5001_UNSUPPORTED_TYPE = "E5001",
        E5002_CODEGEN_FAILURE = "E5002",
        E5003_LINK_FAILURE = "E5003",

        E6001_DIVISION_BY_ZERO = "E6001",
        E6002_INTEGER_OVERFLOW = "E6002",
        E6003_INDEX_OUT_OF_BOUNDS = "E6003",
        E6004_ALLOCATION_FAILURE = "E6004",
        E6005_IO_ERROR = "E6005",
        E6006_ASSERTION_FAILED = "E6006",
        E6007_VALUE_ERROR = "E6007",

        E7001_CLI_USAGE = "E7001",
        E7002_FILE_NOT_FOUND = "E7002",
        E7003_FILE_IO_ERROR = "E7003",

        W2001_UNREACHABLE_CODE = "W2001",
        W2002_UNUSED_VARIABLE = "W2002",
        W2003_UNUSED_FUNCTION = "W2003",
        W2004_UNUSED_PARAMETER = "W2004",
    }
}

#[cfg(test)]
mod tests {
    use super::DiagnosticCode;
    use super::codes;

    #[test]
    fn formats_and_compares_codes() {
        let code = DiagnosticCode::new("E0301");
        assert_eq!(code.as_str(), "E0301");
        assert_eq!(code.to_string(), "E0301");
        assert_eq!(code, codes::E0301_TYPE_MISMATCH_ASSIGNMENT);
        assert_ne!(code, codes::E0302_TYPE_MISMATCH_ARGUMENT);
    }

    #[test]
    fn catalog_contains_the_documented_prefixes() {
        let catalog = [
            codes::E0001_INVALID_CHARACTER,
            codes::E1001_UNEXPECTED_TOKEN,
            codes::E2001_UNDEFINED_NAME,
            codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
            codes::E4001_INVALID_IR,
            codes::E5001_UNSUPPORTED_TYPE,
            codes::E6001_DIVISION_BY_ZERO,
            codes::E6004_ALLOCATION_FAILURE,
            codes::E7001_CLI_USAGE,
            codes::W2001_UNREACHABLE_CODE,
        ];

        for code in catalog {
            let text = code.as_str();
            assert_eq!(text.len(), 5, "unexpected code length: {text}");
            assert!(
                text.starts_with('E') || text.starts_with('W'),
                "unexpected code prefix: {text}"
            );
            assert!(
                text[1..]
                    .chars()
                    .all(|character| character.is_ascii_digit()),
                "unexpected code digits: {text}"
            );
        }
    }
}
