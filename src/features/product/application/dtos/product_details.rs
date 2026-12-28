use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use crate::{
    features::product::{
        application::ports::{AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError},
        domain::{
            Product, ProductAttributeValue, ProductId, ProductImage, ProductSlug, ProductTitleEn,
            ProductTitleFa, ProductVariant,
        },
    },
    shared::kernel::{AttributeId, CategoryId, ProductTypeId},
};

/// Display details of the attribute option selected by a stored
/// product attribute value.
///
/// Deliberately id-less: an option is always presented inside the
/// attribute that owns it, so clients never need its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductAttributeOptionDetails {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

/// A single value of a product attribute: either the attribute
/// option the stored value selects, or the free-form product
/// attribute value itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductAttributeValueDetails {
    Option(ProductAttributeOptionDetails),
    Value(String),
}

/// One attribute of a product: its display details, resolved from
/// the attribute feature through the [`AttributeCatalog`] port
/// (Product depends on no attribute aggregate or repository), plus
/// the product's values for it.
///
/// Attributes carry no id. A stored value whose attribute no longer
/// exists cannot be represented in this model and is omitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductAttributeDetails {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub values: Vec<ProductAttributeValueDetails>,
}

/// The product as returned by the product use cases: the aggregate's
/// fields plus its attributes, each with display details and the
/// product's resolved values (selected options or free-form values).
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
    pub category_ids: Vec<CategoryId>,
    pub product_type_id: ProductTypeId,
    pub price_minor: i64,
    pub currency: String,
    pub stock_quantity: i64,
    pub images: Vec<ProductImage>,
    pub attributes: Vec<ProductAttributeDetails>,
    /// The product's variants, batch-loaded by the caller (empty
    /// for Simple products). The mode is derived from this:
    /// no variants = Simple, any variant = Variable.
    pub variants: Vec<ProductVariant>,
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
            category_ids: product.category_ids().to_vec(),
            product_type_id: product.product_type_id(),
            price_minor: product.price_minor(),
            currency: product.currency().to_owned(),
            stock_quantity: product.stock_quantity(),
            images: product.images().to_vec(),
            attributes: resolve_attributes(product.attribute_values(), attribute_details),
            variants: Vec::new(),
            created_at: product.created_at(),
            updated_at: product.updated_at(),
        }
    }
}

/// Groups the product's stored values by attribute (preserving the
/// stored order) and resolves each group against the catalog
/// details: values whose attribute no longer exists, or whose
/// selected option is gone, are omitted.
fn resolve_attributes(
    values: &[ProductAttributeValue],
    attribute_details: &HashMap<AttributeId, AttributeCatalogDetails>,
) -> Vec<ProductAttributeDetails> {
    let mut attributes: Vec<ProductAttributeDetails> = Vec::new();
    let mut index_by_attribute_id: HashMap<AttributeId, usize> = HashMap::new();

    for value in values {
        let attribute_id = value.attribute_id();

        let Some(details) = attribute_details.get(&attribute_id) else {
            continue;
        };

        let Some(resolved) = resolve_value(value, details) else {
            continue;
        };

        let index = *index_by_attribute_id
            .entry(attribute_id)
            .or_insert_with(|| {
                attributes.push(ProductAttributeDetails {
                    code: details.code.clone(),
                    title_fa: details.title_fa.clone(),
                    title_en: details.title_en.clone(),
                    data_type: details.data_type.clone(),
                    unit: details.unit.clone(),
                    values: Vec::new(),
                });
                attributes.len() - 1
            });

        attributes[index].values.push(resolved);
    }

    attributes
}

/// Resolves one stored value against its attribute's catalog
/// details: an option-backed value becomes the selected option, a
/// free-form value becomes the stored text. Returns `None` when the
/// selected option no longer exists on the attribute.
fn resolve_value(
    value: &ProductAttributeValue,
    details: &AttributeCatalogDetails,
) -> Option<ProductAttributeValueDetails> {
    if let Some(option_id) = value.option_id() {
        let option = details
            .options
            .iter()
            .find(|option| option.id == option_id)?;

        return Some(ProductAttributeValueDetails::Option(
            ProductAttributeOptionDetails {
                code: option.code.clone(),
                title_fa: option.title_fa.clone(),
                title_en: option.title_en.clone(),
            },
        ));
    }

    value
        .value()
        .map(|value| ProductAttributeValueDetails::Value(value.to_owned()))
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
