pub mod dtos;
pub mod ports;
pub mod use_cases;

pub use dtos::{
    ProductAttributeDetails, ProductAttributeOptionDetails, ProductAttributeValueDetails,
    ProductAttributeValueInput, ProductDetails, ProductImageInput, ProductListFilter, ProductMode,
    ProductVariantDetails, ProductVariantOptionDetails, VariantAttributeDetails,
    VariantEnrichmentError, VariantOptionDetails, attach_enriched_variants,
    attach_enriched_variants_degraded, attach_enriched_variants_to_products,
    enrich_product_variants, enrich_product_variants_degraded,
};
pub use ports::{
    AttributeCatalog, AttributeCatalogError, AttributeValueCandidate, AttributeValueRejection,
    ProductRepository, ProductRepositoryError, ProductTypeCatalog, ProductTypeCatalogError,
    ProductTypeSnapshot, ProductTypeStatus, ProductVariantRepository,
    ProductVariantRepositoryError, ValidatedAttributeValue,
};
pub use use_cases::{
    CreateProduct, CreateProductCommand, CreateProductError, CreateProductVariant,
    CreateProductVariantCommand, CreateProductVariantError, DeleteProduct, DeleteProductError,
    DeleteProductVariant, DeleteProductVariantCommand, DeleteProductVariantError, GetProductById,
    GetProductByIdError, GetProductBySlug, GetProductBySlugError, GetProductVariant,
    GetProductVariantError, ListProductVariants, ListProductVariantsError, ListProducts,
    ListProductsError, ProductAttributeValueValidationError, RemoveProductAttributeValue,
    RemoveProductAttributeValueCommand, RemoveProductAttributeValueError, SetProductAttributeValue,
    SetProductAttributeValueCommand, SetProductAttributeValueError, UpdateProductDetails,
    UpdateProductDetailsCommand, UpdateProductDetailsError, UpdateProductVariant,
    UpdateProductVariantCommand, UpdateProductVariantError,
};

#[cfg(test)]
pub use ports::{
    MockAttributeCatalog, MockProductRepository, MockProductTypeCatalog,
    MockProductVariantRepository,
};
