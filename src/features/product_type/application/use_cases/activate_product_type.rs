use std::sync::Arc;

use chrono::Utc;

use crate::features::product_type::{
    application::ports::{
        AttributeCatalog, AttributeCatalogError, AttributeCatalogStatus, ProductTypeRepository,
        ProductTypeRepositoryError,
    },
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
    /// axis, or a required product-level attribute) is not active.
    #[error("A linked attribute is not active")]
    LinkedAttributeNotActive,

    /// A variant-axis link points at a non-select attribute.
    #[error("Only select attributes can be variant axes")]
    VariantAxisRequiresSelectAttribute,

    #[error("Failed to load attribute")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),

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
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl ActivateProductType {
    pub fn new(
        repository: Arc<dyn ProductTypeRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            repository,
            attribute_catalog,
        }
    }

    /// Activation policy for linked attributes (batch-validated
    /// before the status change):
    ///
    /// - a missing or archived linked attribute always blocks
    ///   activation;
    /// - a variant-axis attribute must be active and select;
    /// - a required non-axis attribute must be active;
    /// - an optional non-axis attribute may still be draft: it is
    ///   not needed to create products today, attaching draft
    ///   attributes stays allowed, and product/variant creation
    ///   independently refuses draft attributes (§2), so activating
    ///   the product type cannot make an unusable attribute
    ///   referenceable. Archiving or deleting it later is still
    ///   possible via the existing attribute flows.
    pub async fn execute(
        &self,
        command: ActivateProductTypeCommand,
    ) -> Result<(), ActivateProductTypeError> {
        let mut product_type = self
            .repository
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(ActivateProductTypeError::ProductTypeNotFound)?;

        let links = self
            .repository
            .list_attribute_links(command.product_type_id)
            .await?;

        if !links.is_empty() {
            let linked_ids: Vec<_> = links.iter().map(|link| link.attribute_id).collect();

            let snapshots = self
                .attribute_catalog
                .attribute_snapshots(&linked_ids)
                .await
                .map_err(ActivateProductTypeError::AttributeCatalogUnavailable)?;

            for link in &links {
                let snapshot = snapshots
                    .get(&link.attribute_id)
                    .ok_or(ActivateProductTypeError::LinkedAttributeNotFound)?;

                let must_be_active = link.is_variant_axis || link.is_required;

                if snapshot.status == AttributeCatalogStatus::Archived
                    || (must_be_active && snapshot.status != AttributeCatalogStatus::Active)
                {
                    return Err(ActivateProductTypeError::LinkedAttributeNotActive);
                }

                if link.is_variant_axis && snapshot.data_type != "select" {
                    return Err(ActivateProductTypeError::VariantAxisRequiresSelectAttribute);
                }
            }
        }

        let expected_updated_at = product_type.updated_at();
        product_type.activate(Utc::now())?;

        self.repository
            .update(product_type, expected_updated_at)
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use mockall::predicate::eq;

    use super::*;
    use crate::{
        features::product_type::{
            application::{
                ports::{AttributeCatalogSnapshot, MockAttributeCatalog},
                read_models::ProductTypeAttributeLink,
            },
            domain::{ProductType, ProductTypeCode, ProductTypeTitleEn, ProductTypeTitleFa},
        },
        shared::kernel::AttributeId,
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

    fn link(
        attribute_id: AttributeId,
        is_required: bool,
        is_variant_axis: bool,
    ) -> ProductTypeAttributeLink {
        ProductTypeAttributeLink {
            attribute_id,
            is_required,
            is_variant_axis,
        }
    }

    fn snapshot(status: AttributeCatalogStatus, data_type: &str) -> AttributeCatalogSnapshot {
        AttributeCatalogSnapshot {
            status,
            data_type: data_type.to_owned(),
        }
    }

    fn use_case(
        product_type: ProductType,
        links: Vec<ProductTypeAttributeLink>,
        snapshots: HashMap<AttributeId, AttributeCatalogSnapshot>,
        expect_update: bool,
    ) -> (ActivateProductType, ProductTypeId) {
        let product_type_id = product_type.id();

        let mut repository =
            crate::features::product_type::application::ports::MockProductTypeRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(product_type_id))
            .times(1)
            .returning(move |_| Ok(Some(product_type.clone())));
        repository
            .expect_list_attribute_links()
            .with(eq(product_type_id))
            .times(1)
            .returning(move |_| Ok(links.clone()));
        repository
            .expect_update()
            .times(if expect_update { 1 } else { 0 })
            .returning(|pt, _| Ok(pt));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_snapshots()
            .returning(move |_| Ok(snapshots.clone()));

        (
            ActivateProductType::new(Arc::new(repository), Arc::new(catalog)),
            product_type_id,
        )
    }

    #[tokio::test]
    async fn activates_when_all_linked_attributes_are_active() {
        let axis_id = AttributeId::new();
        let (use_case, id) = use_case(
            draft_product_type(),
            vec![link(axis_id, false, true)],
            HashMap::from([(axis_id, snapshot(AttributeCatalogStatus::Active, "select"))]),
            true,
        );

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
    async fn blocks_activation_when_axis_attribute_is_draft() {
        let axis_id = AttributeId::new();
        let (use_case, id) = use_case(
            draft_product_type(),
            vec![link(axis_id, false, true)],
            HashMap::from([(axis_id, snapshot(AttributeCatalogStatus::Draft, "select"))]),
            false,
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
    async fn blocks_activation_when_required_attribute_is_draft() {
        let required_id = AttributeId::new();
        let (use_case, id) = use_case(
            draft_product_type(),
            vec![link(required_id, true, false)],
            HashMap::from([(required_id, snapshot(AttributeCatalogStatus::Draft, "text"))]),
            false,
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
    async fn allows_activation_with_draft_optional_attribute() {
        // Documented policy: optional non-axis draft attributes do
        // not block activation; product creation still cannot
        // reference them while draft.
        let optional_id = AttributeId::new();
        let (use_case, id) = use_case(
            draft_product_type(),
            vec![link(optional_id, false, false)],
            HashMap::from([(optional_id, snapshot(AttributeCatalogStatus::Draft, "text"))]),
            true,
        );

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
    async fn blocks_activation_when_a_linked_attribute_is_archived() {
        let optional_id = AttributeId::new();
        let (use_case, id) = use_case(
            draft_product_type(),
            vec![link(optional_id, false, false)],
            HashMap::from([(
                optional_id,
                snapshot(AttributeCatalogStatus::Archived, "text"),
            )]),
            false,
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
    async fn blocks_activation_when_a_linked_attribute_is_missing() {
        let gone_id = AttributeId::new();
        let (use_case, id) = use_case(
            draft_product_type(),
            vec![link(gone_id, false, false)],
            HashMap::new(),
            false,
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
    async fn blocks_activation_when_axis_attribute_is_not_select() {
        let axis_id = AttributeId::new();
        let (use_case, id) = use_case(
            draft_product_type(),
            vec![link(axis_id, false, true)],
            HashMap::from([(axis_id, snapshot(AttributeCatalogStatus::Active, "text"))]),
            false,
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
}
