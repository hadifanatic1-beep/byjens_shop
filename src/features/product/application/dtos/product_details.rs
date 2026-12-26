use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use crate::{
    features::product::{
        application::ports::{
            AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError,
            AttributeCatalogOptionDetails,
        },
        domain::{
            Product, ProductAttributeValue, ProductId, ProductImage, ProductSlug, ProductTitleEn,
            ProductTitleFa,
        },
    },
    shared::kernel::{AttributeId, AttributeOptionId, CategoryId},
};

/// A stored attribute value together with the display details of its
/// attribute and (for option-based values) the selected option.
///
/// This is the application-layer view of one entry of
/// `Product::attribute_values`: consumers of the product use cases
/// receive this model directly instead of resolving bare ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductAttributeValueDetails {
    pub attribute_id: AttributeId,
    /// Attribute display details; `None` when the attribute no longer
    /// exists (stored values are grandfathered).
    pub attribute: Option<AttributeCatalogDetails>,
    pub option_id: Option<AttributeOptionId>,
    /// Selected option display details; `None` for free values and
    /// when the option no longer exists on the attribute.
    pub option: Option<AttributeCatalogOptionDetails>,
    pub value: Option<String>,
}

impl ProductAttributeValueDetails {
    fn enriched(
        value: &ProductAttributeValue,
        details: Option<&AttributeCatalogDetails>,
    ) -> Self {
        let option = details.and_then(|details| {
            value.option_id().and_then(|option_id| {
                details
                    .options
                    .iter()
                    .find(|option| option.id == option_id)
                    .cloned()
            })
        });

        Self {
            attribute_id: value.attribute_id(),
            attribute: details.cloned(),
            option_id: value.option_id(),
            option,
            value: value.value().map(str::to_owned),
        }
    }
}

/// The product as returned by the product use cases: the aggregate's
/// fields plus every attribute value enriched with its attribute (and
/// option) display details.
///
/// Built via [`ProductDetails::from_product`] /
/// [`ProductDetails::from_products`], which resolve all attribute
/// details in a single batched catalog call. Products without
/// attribute values never touch the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductDetails {
    pub id: ProductId,
    pub title_fa: ProductTitleFa,
    pub title_en: ProductTitleEn,
    pub slug: ProductSlug,
    pub description: Option<String>,
    pub category_id: Option<CategoryId>,
    pub price_minor: i64,
    pub currency: String,
    pub stock_quantity: i64,
    pub images: Vec<ProductImage>,
    pub attribute_values: Vec<ProductAttributeValueDetails>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ProductDetails {
    pub async fn from_product(
        product: Product,
        catalog: &dyn AttributeCatalog,
    ) -> Result<Self, AttributeCatalogError> {
        let mut details = Self::from_products(vec![product], catalog).await?;
        Ok(details
            .pop()
            .expect("one product in, one product details out"))
    }

    pub async fn from_products(
        products: Vec<Product>,
        catalog: &dyn AttributeCatalog,
    ) -> Result<Vec<Self>, AttributeCatalogError> {
        let attribute_details = load_attribute_details(catalog, &products).await?;

        Ok(products
            .into_iter()
            .map(|product| Self::from_product_with_details(product, &attribute_details))
            .collect())
    }

    fn from_product_with_details(
        product: Product,
        attribute_details: &HashMap<AttributeId, AttributeCatalogDetails>,
    ) -> Self {
        Self {
            id: product.id(),
            title_fa: product.title_fa().clone(),
            title_en: product.title_en().clone(),
            slug: product.slug().clone(),
            description: product.description().map(str::to_owned),
            category_id: product.category_id(),
            price_minor: product.price_minor(),
            currency: product.currency().to_owned(),
            stock_quantity: product.stock_quantity(),
            images: product.images().to_vec(),
            attribute_values: product
                .attribute_values()
                .iter()
                .map(|value| {
                    ProductAttributeValueDetails::enriched(
                        value,
                        attribute_details.get(&value.attribute_id()),
                    )
                })
                .collect(),
            created_at: product.created_at(),
            updated_at: product.updated_at(),
        }
    }
}

/// Loads the display details of every attribute referenced by the
/// given products in one deduplicated catalog call. Returns an empty
/// map (without calling the catalog) when no product has attribute
/// values.
async fn load_attribute_details(
    catalog: &dyn AttributeCatalog,
    products: &[Product],
) -> Result<HashMap<AttributeId, AttributeCatalogDetails>, AttributeCatalogError> {
    let attribute_ids: Vec<AttributeId> = products
        .iter()
        .flat_map(|product| {
            product
                .attribute_values()
                .iter()
                .map(ProductAttributeValue::attribute_id)
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    if attribute_ids.is_empty() {
        return Ok(HashMap::new());
    }

    catalog.attribute_details(&attribute_ids).await
}
