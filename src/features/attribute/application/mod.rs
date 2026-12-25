pub mod dtos;
pub mod ports;
pub mod read_models;
pub mod services;
pub mod use_cases;

pub use ports::{
    AttributeReadRepository, AttributeReadRepositoryError, AttributeRepository,
    AttributeRepositoryError,
};
pub use services::{
    AttributeValueCandidate, AttributeValueRejection, AttributeValueValidationError,
    AttributeValueValidator, ValidatedAttributeValue,
};
pub use use_cases::{
    activate_attribute::{ActivateAttribute, ActivateAttributeCommand, ActivateAttributeError},
    activate_attribute_option::{
        ActivateAttributeOption, ActivateAttributeOptionCommand, ActivateAttributeOptionError,
    },
    add_attribute_option::{
        AddAttributeOption, AddAttributeOptionCommand, AddAttributeOptionError,
    },
    archive_attribute::{ArchiveAttribute, ArchiveAttributeCommand, ArchiveAttributeError},
    change_attribute_unit::{
        ChangeAttributeUnit, ChangeAttributeUnitCommand, ChangeAttributeUnitError,
    },
    create_attribute::{CreateAttribute, CreateAttributeCommand, CreateAttributeError},
    deactivate_attribute_option::{
        DeactivateAttributeOption, DeactivateAttributeOptionCommand, DeactivateAttributeOptionError,
    },
    get_attribute_by_code::{GetAttributeByCode, GetAttributeByCodeError},
    get_attribute_by_id::{GetAttributeById, GetAttributeByIdError},
    list_attributes::{ListAttributes, ListAttributesError},
    reorder_attribute_options::{
        ReorderAttributeOptions, ReorderAttributeOptionsCommand, ReorderAttributeOptionsError,
    },
    update_attribute_details::{
        UpdateAttributeDetails, UpdateAttributeDetailsCommand, UpdateAttributeDetailsError,
    },
    update_attribute_option_details::{
        UpdateAttributeOptionDetails, UpdateAttributeOptionDetailsCommand,
        UpdateAttributeOptionDetailsError,
    },
};

#[cfg(test)]
pub use ports::{MockAttributeReadRepository, MockAttributeRepository};
