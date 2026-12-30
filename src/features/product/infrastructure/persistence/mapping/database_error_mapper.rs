use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::product::application::ports::ProductRepositoryError;

pub fn map_diesel_error(error: DieselError) -> ProductRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_products_slug") => ProductRepositoryError::DuplicateSlug,
                _ => {
                    tracing::error!("Unexpected unique constraint violation");
                    ProductRepositoryError::Storage("Unexpected unique constraint violation".into())
                }
            }
        }

        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation, info) => {
            match info.constraint_name() {
                Some("fk_product_categories_category") => ProductRepositoryError::CategoryNotFound,
                Some("fk_products_product_type") => ProductRepositoryError::ProductTypeNotFound,
                // The composite FK (product_type_id, axis_config_version_id)
                // rejects any version that does not belong to the
                // product's own product type.
                Some("fk_products_axis_config_version") => {
                    ProductRepositoryError::ProductTypeAxisConfigChanged
                }
                _ => {
                    tracing::error!(
                        constraint = ?info.constraint_name(),
                        "Foreign key constraint violation"
                    );

                    ProductRepositoryError::Storage("Foreign key constraint violation".into())
                }
            }
        }

        // The commit-time constraint trigger that keeps products bound
        // to sealed versions only reports its rejections with SQLSTATE
        // 23514 (check violation) under a named constraint, which
        // Diesel surfaces as `CheckViolation`.
        DieselError::DatabaseError(DatabaseErrorKind::CheckViolation, info)
            if info.constraint_name() == Some("fk_products_axis_config_version_sealed") =>
        {
            ProductRepositoryError::ProductTypeAxisConfigChanged
        }

        DieselError::NotFound => ProductRepositoryError::NotFound,

        other => {
            tracing::error!("Database operation failed: {other}");
            ProductRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> ProductRepositoryError {
    tracing::error!("Failed to get database connection: {error}");
    ProductRepositoryError::Storage(Box::new(error))
}

pub fn map_variant_diesel_error(
    error: DieselError,
) -> crate::features::product::application::ports::ProductVariantRepositoryError {
    use crate::features::product::application::ports::ProductVariantRepositoryError;

    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_product_variants_combination") => {
                    ProductVariantRepositoryError::DuplicateCombination
                }
                Some("uq_product_variants_sku_ci") => ProductVariantRepositoryError::DuplicateSku,
                _ => {
                    tracing::error!("Unexpected variant unique constraint violation");
                    ProductVariantRepositoryError::Storage(
                        "Unexpected unique constraint violation".into(),
                    )
                }
            }
        }

        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation, info) => {
            match info.constraint_name() {
                Some("fk_product_variants_product") => ProductVariantRepositoryError::NotFound,
                _ => {
                    tracing::error!(
                        constraint = ?info.constraint_name(),
                        "Variant foreign key constraint violation"
                    );
                    ProductVariantRepositoryError::Storage(
                        "Foreign key constraint violation".into(),
                    )
                }
            }
        }

        // See map_diesel_error: the deferred cardinality trigger
        // is unreachable when repository writes maintain the
        // invariant in the same transaction.
        DieselError::DatabaseError(DatabaseErrorKind::CheckViolation, info)
            if info.constraint_name() == Some("ck_sellable_items_cardinality") =>
        {
            tracing::error!("Sellable item cardinality violation at commit: {info:?}");
            ProductVariantRepositoryError::Storage(
                "Sellable item cardinality violation at commit".into(),
            )
        }

        // See map_diesel_error: the deferred cardinality trigger
        // is unreachable when repository writes maintain the
        // invariant in the same transaction.
        DieselError::DatabaseError(DatabaseErrorKind::CheckViolation, info)
            if info.constraint_name() == Some("ck_sellable_items_cardinality") =>
        {
            tracing::error!("Sellable item cardinality violation at commit: {info:?}");
            ProductVariantRepositoryError::Storage(
                "Sellable item cardinality violation at commit".into(),
            )
        }

        DieselError::NotFound => ProductVariantRepositoryError::NotFound,

        other => {
            tracing::error!("Database operation failed: {other}");
            ProductVariantRepositoryError::Storage(Box::new(other))
        }
    }
}
