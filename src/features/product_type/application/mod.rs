pub mod dtos;
pub mod ports;
pub mod read_models;
pub mod use_cases;

pub use ports::{
    AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError, AttributeCatalogSnapshot,
    AttributeCatalogStatus, ProductTypeReadRepository, ProductTypeReadRepositoryError,
    ProductTypeRepository, ProductTypeRepositoryError, ProductVariantCatalog,
    ProductVariantCatalogError,
};
pub use use_cases::{
    activate_product_type::{
        ActivateProductType, ActivateProductTypeCommand, ActivateProductTypeError,
    },
    archive_product_type::{
        ArchiveProductType, ArchiveProductTypeCommand, ArchiveProductTypeError,
    },
    attach_attribute_to_product_type::{
        AttachAttributeToProductType, AttachAttributeToProductTypeCommand,
        AttachAttributeToProductTypeError,
    },
    create_product_type::{CreateProductType, CreateProductTypeCommand, CreateProductTypeError},
    detach_attribute_from_product_type::{
        DetachAttributeFromProductType, DetachAttributeFromProductTypeCommand,
        DetachAttributeFromProductTypeError,
    },
    get_product_type_by_code::{GetProductTypeByCode, GetProductTypeByCodeError},
    get_product_type_by_id::{GetProductTypeById, GetProductTypeByIdError},
    list_product_type_attributes::{ListProductTypeAttributes, ListProductTypeAttributesError},
    list_product_types::{ListProductTypes, ListProductTypesError},
    update_product_type_details::{
        UpdateProductTypeDetails, UpdateProductTypeDetailsCommand, UpdateProductTypeDetailsError,
    },
};

#[cfg(test)]
pub use ports::{
    MockAttributeCatalog, MockProductTypeReadRepository, MockProductTypeRepository,
    MockProductVariantCatalog,
};
