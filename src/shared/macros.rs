#[macro_export]
macro_rules! impl_app_state_extractor {
    ($source:ty => $target:ty, $field:ident) => {
        impl axum::extract::FromRef<$source> for $target {
            fn from_ref(state: &$source) -> Self {
                state.$field.clone()
            }
        }
    };
}
