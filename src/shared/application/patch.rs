/// The change a PATCH-style command asks for on a single field.
///
/// This is the application-layer spelling of a partial update and has
/// nothing to do with the transport: an HTTP body, a gRPC message or a
/// message-queue event all translate into it before reaching a use
/// case.
///
/// - [`FieldPatch::Unchanged`] — the field was not part of the request.
/// - [`FieldPatch::Clear`] — the field must be set to "no value".
/// - [`FieldPatch::Set`] — the field must be set to the given value.
///
/// Using a three-state type instead of `Option<Option<T>>` keeps the
/// intent readable at every use site and makes the "clear" case
/// impossible to confuse with "not provided".
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FieldPatch<T> {
    #[default]
    Unchanged,
    Clear,
    Set(T),
}

impl<T> FieldPatch<T> {
    /// Applies the patch to an existing value.
    ///
    /// Returns `None` when the field is unchanged, `Some(None)` when it
    /// must be cleared and `Some(Some(value))` when it must be replaced.
    pub fn into_change(self) -> Option<Option<T>> {
        match self {
            Self::Unchanged => None,
            Self::Clear => Some(None),
            Self::Set(value) => Some(Some(value)),
        }
    }

    pub fn is_unchanged(&self) -> bool {
        matches!(self, Self::Unchanged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_asks_for_no_change() {
        let patch: FieldPatch<String> = FieldPatch::Unchanged;

        assert!(patch.is_unchanged());
        assert_eq!(patch.into_change(), None);
    }

    #[test]
    fn clear_asks_for_removal() {
        let patch: FieldPatch<String> = FieldPatch::Clear;

        assert!(!patch.is_unchanged());
        assert_eq!(patch.into_change(), Some(None));
    }

    #[test]
    fn set_asks_for_replacement() {
        let patch = FieldPatch::Set("value".to_owned());

        assert!(!patch.is_unchanged());
        assert_eq!(patch.into_change(), Some(Some("value".to_owned())));
    }
}
