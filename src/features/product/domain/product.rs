use chrono::{DateTime, Utc};

use crate::features::{
    attribute::domain::value_objects::AttributeId,
    product::constraints::PRODUCT_DESCRIPTION_MAX_LENGTH,
};

use super::{
    error::ProductError,
    product_attribute_value::ProductAttributeValue,
    value_objects::{ProductId, ProductSlug, ProductTitleEn, ProductTitleFa},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    id: ProductId,
    title_fa: ProductTitleFa,
    title_en: ProductTitleEn,
    slug: ProductSlug,
    description: Option<String>,
    attribute_values: Vec<ProductAttributeValue>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Product {
    /// Creates a new product.
    pub fn create(
        id: ProductId,
        title_fa: impl Into<String>,
        title_en: impl Into<String>,
        slug: impl Into<String>,
        description: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<Self, ProductError> {
        Ok(Self {
            id,
            title_fa: ProductTitleFa::new(title_fa)?,
            title_en: ProductTitleEn::new(title_en)?,
            slug: ProductSlug::new(slug)?,
            description: Self::normalize_description(description)?,
            attribute_values: Vec::new(),
            created_at: now,
            updated_at: now,
        })
    }

    /// Reconstitutes a product from persisted data.
    ///
    /// The value objects are already validated at this point.
    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: ProductId,
        title_fa: ProductTitleFa,
        title_en: ProductTitleEn,
        slug: ProductSlug,
        description: Option<String>,
        attribute_values: Vec<ProductAttributeValue>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            title_fa,
            title_en,
            slug,
            description,
            attribute_values,
            created_at,
            updated_at,
        }
    }

    /// Changes the Persian title.
    pub fn change_title_fa(&mut self, title: impl Into<String>) -> Result<(), ProductError> {
        self.title_fa = ProductTitleFa::new(title)?;

        Ok(())
    }

    /// Changes the English title.
    pub fn change_title_en(&mut self, title: impl Into<String>) -> Result<(), ProductError> {
        self.title_en = ProductTitleEn::new(title)?;

        Ok(())
    }

    /// Changes the product slug.
    pub fn change_slug(&mut self, slug: impl Into<String>) -> Result<(), ProductError> {
        self.slug = ProductSlug::new(slug)?;

        Ok(())
    }

    /// Changes the product description.
    ///
    /// The description is normalized the same way as on creation: it is
    /// trimmed, a blank description becomes `None`, and descriptions longer
    /// than the allowed maximum are rejected.
    pub fn change_description(&mut self, description: Option<String>) -> Result<(), ProductError> {
        self.description = Self::normalize_description(description)?;

        Ok(())
    }

    /// Adds an attribute value.
    ///
    /// Fails if the attribute already has a value on this product.
    pub fn add_attribute_value(
        &mut self,
        value: ProductAttributeValue,
    ) -> Result<(), ProductError> {
        if self
            .attribute_values
            .iter()
            .any(|v| v.attribute_id() == value.attribute_id())
        {
            return Err(ProductError::DuplicateAttributeValue);
        }

        self.attribute_values.push(value);

        Ok(())
    }

    /// Replaces the value of an existing attribute.
    ///
    /// Fails if the attribute is not set on this product.
    pub fn change_attribute_value(
        &mut self,
        value: ProductAttributeValue,
    ) -> Result<(), ProductError> {
        let slot = self
            .attribute_values
            .iter_mut()
            .find(|v| v.attribute_id() == value.attribute_id())
            .ok_or(ProductError::AttributeValueNotFound)?;

        *slot = value;

        Ok(())
    }

    /// Sets the value of an attribute, adding it when the attribute is not
    /// set on this product yet and replacing the existing value otherwise.
    pub fn set_attribute_value(&mut self, value: ProductAttributeValue) {
        if let Some(slot) = self
            .attribute_values
            .iter_mut()
            .find(|existing| existing.attribute_id() == value.attribute_id())
        {
            *slot = value;
        } else {
            self.attribute_values.push(value);
        }
    }

    /// Removes the value of the given attribute.
    ///
    /// Fails if the attribute is not set on this product.
    pub fn remove_attribute_value(
        &mut self,
        attribute_id: AttributeId,
    ) -> Result<(), ProductError> {
        let before = self.attribute_values.len();

        self.attribute_values
            .retain(|v| v.attribute_id() != attribute_id);

        if self.attribute_values.len() == before {
            return Err(ProductError::AttributeValueNotFound);
        }

        Ok(())
    }

    pub fn id(&self) -> ProductId {
        self.id
    }

    pub fn title_fa(&self) -> &ProductTitleFa {
        &self.title_fa
    }

    pub fn title_en(&self) -> &ProductTitleEn {
        &self.title_en
    }

    pub fn slug(&self) -> &ProductSlug {
        &self.slug
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn attribute_values(&self) -> &[ProductAttributeValue] {
        &self.attribute_values
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }

    fn normalize_description(description: Option<String>) -> Result<Option<String>, ProductError> {
        let description = description
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        if description
            .as_ref()
            .is_some_and(|value| value.chars().count() > PRODUCT_DESCRIPTION_MAX_LENGTH)
        {
            return Err(ProductError::DescriptionTooLong {
                max: PRODUCT_DESCRIPTION_MAX_LENGTH,
            });
        }

        Ok(description)
    }
}
