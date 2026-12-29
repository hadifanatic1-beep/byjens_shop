use std::sync::Arc;

use chrono::Utc;

use crate::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{ProductTypeError, ProductTypeId},
};

#[derive(Debug, thiserror::Error)]
pub enum ActivateProductTypeError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    /// A linked attribute no longer exists.
    #[error("A linked attribute was not found")]
    LinkedAttributeNotFound,

    /// A linked attribute that must be usable already (a variant
    /// axis, or a required product-level attribute) is not active,
    /// or a linked attribute is archived.
    #[error("A linked attribute is not active")]
    LinkedAttributeNotActive,

    /// A variant-axis link points at a non-select attribute.
    #[error("Only select attributes can be variant axes")]
    VariantAxisRequiresSelectAttribute,

    #[error(transparent)]
    Domain(#[from] ProductTypeError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

#[derive(Debug)]
pub struct ActivateProductTypeCommand {
    pub product_type_id: ProductTypeId,
}

pub struct ActivateProductType {
    repository: Arc<dyn ProductTypeRepository>,
}

impl ActivateProductType {
    pub fn new(repository: Arc<dyn ProductTypeRepository>) -> Self {
        Self { repository }
    }

    /// Activates the product type. The linked-attribute policy
    /// (missing/archived always blocks; required and variant-axis
    /// attributes must be active; variant axes must be select;
    /// optional non-axis draft attributes may remain linked) is
    /// enforced by `ProductTypeRepository::activate` inside the
    /// activation transaction — under the product type row lock
    /// and per-attribute row locks — so the links and attribute
    /// states it validates are the current committed ones, never
    /// a stale preloaded list. The pre-lock reads here only
    /// drive the domain transition and the optimistic-lock token.
    pub async fn execute(
        &self,
        command: ActivateProductTypeCommand,
    ) -> Result<(), ActivateProductTypeError> {
        let mut product_type = self
            .repository
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(ActivateProductTypeError::ProductTypeNotFound)?;

        let expected_updated_at = product_type.updated_at();
        product_type.activate(Utc::now())?;

        self.repository
            .activate(product_type, expected_updated_at)
            .await
            .map_err(|error| match error {
                ProductTypeRepositoryError::LinkedAttributeNotFound => {
                    ActivateProductTypeError::LinkedAttributeNotFound
                }
                ProductTypeRepositoryError::LinkedAttributeNotActive => {
                    ActivateProductTypeError::LinkedAttributeNotActive
                }
                ProductTypeRepositoryError::VariantAxisRequiresSelectAttribute => {
                    ActivateProductTypeError::VariantAxisRequiresSelectAttribute
                }
                other => ActivateProductTypeError::Repository(other),
            })?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use mockall::predicate::eq;

    use super::*;
    use crate::features::product_type::{
        application::ports::MockProductTypeRepository,
        domain::{ProductType, ProductTypeCode, ProductTypeTitleEn, ProductTypeTitleFa},
    };

    fn draft_product_type() -> ProductType {
        ProductType::create(
            ProductTypeId::new(),
            ProductTypeCode::new("smartphone").unwrap(),
            ProductTypeTitleFa::new("گوشی").unwrap(),
            ProductTypeTitleEn::new("Smartphone").unwrap(),
            None,
            Utc::now(),
        )
        .unwrap()
    }

    #[derive(Clone, Copy, PartialEq)]
    enum ActivateOutcome {
        Success,
        LinkedAttributeNotFound,
        LinkedAttributeNotActive,
        VariantAxisRequiresSelect,
        Never,
    }

    fn use_case(
        found: Option<ProductType>,
        outcome: ActivateOutcome,
    ) -> (ActivateProductType, ProductTypeId) {
        let product_type_id = found.as_ref().map_or_else(ProductTypeId::new, |pt| pt.id());

        let mut repository = MockProductTypeRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(product_type_id))
            .times(1)
            .returning(move |_| Ok(found.clone()));
        repository
            .expect_activate()
            .times(if outcome == ActivateOutcome::Never {
                0
            } else {
                1
            })
            .returning(move |pt, _| match outcome {
                ActivateOutcome::Success => Ok(pt),
                ActivateOutcome::LinkedAttributeNotFound => {
                    Err(ProductTypeRepositoryError::LinkedAttributeNotFound)
                }
                ActivateOutcome::LinkedAttributeNotActive => {
                    Err(ProductTypeRepositoryError::LinkedAttributeNotActive)
                }
                ActivateOutcome::VariantAxisRequiresSelect => {
                    Err(ProductTypeRepositoryError::VariantAxisRequiresSelectAttribute)
                }
                ActivateOutcome::Never => unreachable!("times(0) expectation"),
            });

        (
            ActivateProductType::new(Arc::new(repository)),
            product_type_id,
        )
    }

    #[tokio::test]
    async fn activates_when_repository_validation_passes() {
        let (use_case, id) = use_case(Some(draft_product_type()), ActivateOutcome::Success);

        assert!(
            use_case
                .execute(ActivateProductTypeCommand {
                    product_type_id: id
                })
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn maps_missing_linked_attribute_error() {
        let (use_case, id) = use_case(
            Some(draft_product_type()),
            ActivateOutcome::LinkedAttributeNotFound,
        );

        let result = use_case
            .execute(ActivateProductTypeCommand {
                product_type_id: id,
            })
            .await;

        assert!(matches!(
            result,
            Err(ActivateProductTypeError::LinkedAttributeNotFound)
        ));
    }

    #[tokio::test]
    async fn maps_not_active_linked_attribute_error() {
        let (use_case, id) = use_case(
            Some(draft_product_type()),
            ActivateOutcome::LinkedAttributeNotActive,
        );

        let result = use_case
            .execute(ActivateProductTypeCommand {
                product_type_id: id,
            })
            .await;

        assert!(matches!(
            result,
            Err(ActivateProductTypeError::LinkedAttributeNotActive)
        ));
    }

    #[tokio::test]
    async fn maps_non_select_axis_error() {
        let (use_case, id) = use_case(
            Some(draft_product_type()),
            ActivateOutcome::VariantAxisRequiresSelect,
        );

        let result = use_case
            .execute(ActivateProductTypeCommand {
                product_type_id: id,
            })
            .await;

        assert!(matches!(
            result,
            Err(ActivateProductTypeError::VariantAxisRequiresSelectAttribute)
        ));
    }

    #[tokio::test]
    async fn returns_not_found_for_missing_product_type() {
        let (use_case, id) = use_case(None, ActivateOutcome::Never);

        let result = use_case
            .execute(ActivateProductTypeCommand {
                product_type_id: id,
            })
            .await;

        assert!(matches!(
            result,
            Err(ActivateProductTypeError::ProductTypeNotFound)
        ));
    }

    #[tokio::test]
    async fn rejects_already_active_product_type_without_repository_call() {
        let mut active = draft_product_type();
        active.activate(Utc::now()).unwrap();
        let (use_case, id) = use_case(Some(active), ActivateOutcome::Never);

        let result = use_case
            .execute(ActivateProductTypeCommand {
                product_type_id: id,
            })
            .await;

        assert!(matches!(
            result,
            Err(ActivateProductTypeError::Domain(_))
        ));
    }
}
