use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::{
    features::product::constraints::{
        PRODUCT_CURRENCY_LENGTH, PRODUCT_DEFAULT_CURRENCY, PRODUCT_DESCRIPTION_MAX_LENGTH,
    },
    shared::kernel::{AttributeId, CategoryId, ProductTypeAxisConfigVersionId, ProductTypeId},
};

use super::{
    error::ProductError,
    product_attribute_value::ProductAttributeValue,
    product_image::ProductImage,
    value_objects::{ProductId, ProductSlug, ProductTitleEn, ProductTitleFa},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    id: ProductId,
    title_fa: ProductTitleFa,
    title_en: ProductTitleEn,
    slug: ProductSlug,
    description: Option<String>,
    categories: Vec<CategoryId>,
    product_type_id: ProductTypeId,
    /// The exact sealed axis configuration version of the product type
    /// that was current when this product was created. A historical,
    /// immutable binding: it is fixed at creation and never follows the
    /// product type's later publications.
    axis_config_version_id: ProductTypeAxisConfigVersionId,
    price_minor: i64,
    currency: String,
    stock_quantity: i64,
    images: Vec<ProductImage>,
    attribute_values: Vec<ProductAttributeValue>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Product {
    /// Creates a new product bound to the axis configuration version
    /// its product type had published at this creation point.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        id: ProductId,
        title_fa: impl Into<String>,
        title_en: impl Into<String>,
        slug: impl Into<String>,
        description: Option<String>,
        product_type_id: ProductTypeId,
        axis_config_version_id: ProductTypeAxisConfigVersionId,
        now: DateTime<Utc>,
    ) -> Result<Self, ProductError> {
        Ok(Self {
            id,
            title_fa: ProductTitleFa::new(title_fa)?,
            title_en: ProductTitleEn::new(title_en)?,
            slug: ProductSlug::new(slug)?,
            description: Self::normalize_description(description)?,
            categories: Vec::new(),
            product_type_id,
            axis_config_version_id,
            price_minor: 0,
            currency: PRODUCT_DEFAULT_CURRENCY.to_owned(),
            stock_quantity: 0,
            images: Vec::new(),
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
        categories: Vec<CategoryId>,
        product_type_id: ProductTypeId,
        axis_config_version_id: ProductTypeAxisConfigVersionId,
        price_minor: i64,
        currency: String,
        stock_quantity: i64,
        images: Vec<ProductImage>,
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
            categories,
            product_type_id,
            axis_config_version_id,
            price_minor,
            currency,
            stock_quantity,
            images,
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

    /// The categories this product belongs to, in membership order.
    /// Membership is exact: belonging to a category never implies
    /// membership of its parent (or children).
    pub fn category_ids(&self) -> &[CategoryId] {
        &self.categories
    }

    pub fn has_category(&self, category_id: CategoryId) -> bool {
        self.categories.contains(&category_id)
    }

    /// The product type this product belongs to. It is fixed at
    /// creation time and cannot be changed afterwards.
    pub fn product_type_id(&self) -> ProductTypeId {
        self.product_type_id
    }

    /// The exact sealed axis configuration version of the product type
    /// that was current when this product was created. The binding is
    /// historical and immutable: publishing a newer version for the
    /// product type never changes it.
    pub fn axis_config_version_id(&self) -> ProductTypeAxisConfigVersionId {
        self.axis_config_version_id
    }

    /// Replaces the product's category memberships wholesale.
    /// Duplicates are dropped, preserving first-seen order; an
    /// empty list clears all memberships.
    pub fn set_categories(&mut self, categories: Vec<CategoryId>) {
        let mut seen = HashSet::new();
        self.categories = categories
            .into_iter()
            .filter(|category_id| seen.insert(*category_id))
            .collect();
    }

    pub fn price_minor(&self) -> i64 {
        self.price_minor
    }

    pub fn currency(&self) -> &str {
        &self.currency
    }

    /// Sets the price. `price_minor` is the amount in the currency's
    /// smallest unit (e.g. cents, or rial for IRR) and must not be
    /// negative; `currency` is a three-letter code, normalized to
    /// uppercase.
    pub fn change_price(
        &mut self,
        price_minor: i64,
        currency: impl Into<String>,
    ) -> Result<(), ProductError> {
        if price_minor < 0 {
            return Err(ProductError::InvalidPrice);
        }

        let currency = currency.into().trim().to_ascii_uppercase();

        if currency.len() != PRODUCT_CURRENCY_LENGTH
            || !currency.bytes().all(|byte| byte.is_ascii_alphabetic())
        {
            return Err(ProductError::InvalidCurrency);
        }

        self.price_minor = price_minor;
        self.currency = currency;

        Ok(())
    }

    pub fn stock_quantity(&self) -> i64 {
        self.stock_quantity
    }

    pub fn change_stock_quantity(&mut self, stock_quantity: i64) -> Result<(), ProductError> {
        if stock_quantity < 0 {
            return Err(ProductError::InvalidStockQuantity);
        }

        self.stock_quantity = stock_quantity;

        Ok(())
    }

    pub fn images(&self) -> &[ProductImage] {
        &self.images
    }

    /// Replaces the product images. URLs must be unique within the product.
    pub fn set_images(&mut self, images: Vec<ProductImage>) -> Result<(), ProductError> {
        let mut seen_urls = HashSet::new();

        for image in &images {
            if !seen_urls.insert(image.url()) {
                return Err(ProductError::DuplicateImage);
            }
        }

        self.images = images;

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
