pub mod attribute;
pub mod attribute_option;
pub mod error;
pub mod value_objects;

#[cfg(test)]
mod tests;

pub use attribute::Attribute;
pub use attribute_option::AttributeOption;
pub use error::AttributeError;
pub use value_objects::{
    AttributeCode, AttributeCodeError, AttributeDataType, AttributeId, AttributeOptionCode,
    AttributeOptionCodeError, AttributeOptionId, AttributeOptionTitleEn, AttributeOptionTitleError,
    AttributeOptionTitleFa, AttributeStatus, AttributeTitleEn, AttributeTitleError,
    AttributeTitleFa, AttributeUnit, AttributeUnitError,
};
