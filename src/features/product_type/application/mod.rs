pub mod dtos;
pub mod ports;
pub mod read_models;
pub mod use_cases;

pub use ports::{
    AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError, AttributeCatalogSnapshot,
    AttributeCatalogStatus, AxisConfigRepository, AxisConfigRepositoryError,
    ProductTypeReadRepository, ProductTypeReadRepositoryError, ProductTypeRepository,
    ProductTypeRepositoryError,
};
pub use use_cases::{
    activate_product_type::{
        ActivateProductType, ActivateProductTypeCommand, ActivateProductTypeError,
    },
    add_axis_to_axis_config::{
        AddAxisToAxisConfig, AddAxisToAxisConfigCommand, AddAxisToAxisConfigError,
    },
    archive_product_type::{
        ArchiveProductType, ArchiveProductTypeCommand, ArchiveProductTypeError,
    },
    attach_attribute_to_product_type::{
        AttachAttributeToProductType, AttachAttributeToProductTypeCommand,
        AttachAttributeToProductTypeError,
    },
    create_axis_config_draft::{
        CreateAxisConfigDraft, CreateAxisConfigDraftCommand, CreateAxisConfigDraftError,
    },
    create_product_type::{CreateProductType, CreateProductTypeCommand, CreateProductTypeError},
    detach_attribute_from_product_type::{
        DetachAttributeFromProductType, DetachAttributeFromProductTypeCommand,
        DetachAttributeFromProductTypeError,
    },
    get_axis_config_version::{
        GetAxisConfigVersion, GetAxisConfigVersionCommand, GetAxisConfigVersionError,
    },
    get_current_axis_config_version::{
        GetCurrentAxisConfigVersion, GetCurrentAxisConfigVersionError,
    },
    get_product_type_by_code::{GetProductTypeByCode, GetProductTypeByCodeError},
    get_product_type_by_id::{GetProductTypeById, GetProductTypeByIdError},
    list_axis_config_versions::{ListAxisConfigVersions, ListAxisConfigVersionsError},
    list_product_type_attributes::{ListProductTypeAttributes, ListProductTypeAttributesError},
    list_product_types::{ListProductTypes, ListProductTypesError},
    remove_axis_from_axis_config::{
        RemoveAxisFromAxisConfig, RemoveAxisFromAxisConfigCommand, RemoveAxisFromAxisConfigError,
    },
    seal_axis_config_version::{
        SealAxisConfigVersion, SealAxisConfigVersionCommand, SealAxisConfigVersionError,
    },
    update_product_type_details::{
        UpdateProductTypeDetails, UpdateProductTypeDetailsCommand, UpdateProductTypeDetailsError,
    },
};

#[cfg(test)]
pub use ports::{
    MockAttributeCatalog, MockAxisConfigRepository, MockProductTypeReadRepository,
    MockProductTypeRepository,
};
