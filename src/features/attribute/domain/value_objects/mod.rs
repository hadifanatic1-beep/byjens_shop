pub mod attribute_code;
pub mod attribute_data_type;
pub mod attribute_id;
pub mod attribute_option_code;
pub mod attribute_option_id;
pub mod attribute_option_title;
pub mod attribute_status;
pub mod attribute_title;
pub mod attribute_unit;

mod code_rules;

pub use attribute_code::{AttributeCode, AttributeCodeError};
pub use attribute_data_type::AttributeDataType;
pub use attribute_id::AttributeId;
pub use attribute_option_code::{AttributeOptionCode, AttributeOptionCodeError};
pub use attribute_option_id::AttributeOptionId;
pub use attribute_option_title::{
    AttributeOptionTitleEn, AttributeOptionTitleError, AttributeOptionTitleFa,
};
pub use attribute_status::AttributeStatus;
pub use attribute_title::{AttributeTitleEn, AttributeTitleError, AttributeTitleFa};
pub use attribute_unit::{AttributeUnit, AttributeUnitError};
