use chrono::{DateTime, Utc};

use crate::features::category::constraints::CATEGORY_DESCRIPTION_MAX_LENGTH;
use crate::shared::kernel::ProductTypeId;

use super::{
    category_update::CategoryUpdate,
    error::CategoryError,
    value_objects::{CategoryId, CategorySlug, CategorySort, CategoryTitleEn, CategoryTitleFa},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    id: CategoryId,
    title_fa: CategoryTitleFa,
    title_en: CategoryTitleEn,
    slug: CategorySlug,
    description: Option<String>,
    sort: CategorySort,
    parent_id: Option<CategoryId>,
    product_type_id: Option<ProductTypeId>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Category {
    /// Creates a new category.
    pub fn create(
        title_fa: impl Into<String>,
        title_en: impl Into<String>,
        slug: impl Into<String>,
        description: Option<String>,
        sort: i32,
        parent_id: Option<CategoryId>,
        product_type_id: Option<ProductTypeId>,
    ) -> Result<Self, CategoryError> {
        let id = CategoryId::new();

        Self::ensure_not_self_parent(id, parent_id)?;

        let title_fa = CategoryTitleFa::new(title_fa)?;
        let title_en = CategoryTitleEn::new(title_en)?;
        let slug = CategorySlug::new(slug)?;
        let description = Self::normalize_description(description)?;
        let now = Utc::now();

        Ok(Self::from_parts(
            id,
            title_fa,
            title_en,
            slug,
            description,
            sort,
            parent_id,
            product_type_id,
            now,
            now,
        ))
    }

    /// Reconstitutes a category from persisted data.
    ///
    /// The value objects are already validated at this point.
    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: CategoryId,
        title_fa: CategoryTitleFa,
        title_en: CategoryTitleEn,
        slug: CategorySlug,
        description: Option<String>,
        sort: CategorySort,
        parent_id: Option<CategoryId>,
        product_type_id: Option<ProductTypeId>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, CategoryError> {
        Self::ensure_not_self_parent(id, parent_id)?;

        if created_at > updated_at {
            return Err(CategoryError::InvalidStoredTimestamps);
        }

        let description = Self::normalize_description(description)?;

        Ok(Self::from_parts(
            id,
            title_fa,
            title_en,
            slug,
            description,
            sort.value(),
            parent_id,
            product_type_id,
            created_at,
            updated_at,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn from_parts(
        id: CategoryId,
        title_fa: CategoryTitleFa,
        title_en: CategoryTitleEn,
        slug: CategorySlug,
        description: Option<String>,
        sort: i32,
        parent_id: Option<CategoryId>,
        product_type_id: Option<ProductTypeId>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            title_fa,
            title_en,
            slug,
            description,
            sort: CategorySort::new(sort),
            parent_id,
            product_type_id,
            created_at,
            updated_at,
        }
    }

    fn ensure_not_self_parent(
        id: CategoryId,
        parent_id: Option<CategoryId>,
    ) -> Result<(), CategoryError> {
        if parent_id == Some(id) {
            return Err(CategoryError::SelfParenting);
        }

        Ok(())
    }

    /// Trims the description, maps a blank one to `None`, and rejects
    /// descriptions longer than the allowed maximum. This is the same
    /// normalization `product` and `attribute` apply, so the domain — not
    /// only the HTTP layer — owns the invariant.
    fn normalize_description(description: Option<String>) -> Result<Option<String>, CategoryError> {
        let description = description
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        if description
            .as_ref()
            .is_some_and(|value| value.chars().count() > CATEGORY_DESCRIPTION_MAX_LENGTH)
        {
            return Err(CategoryError::DescriptionTooLong {
                max: CATEGORY_DESCRIPTION_MAX_LENGTH,
            });
        }

        Ok(description)
    }

    /// Changes the Persian title.
    pub fn change_title_fa(&mut self, title: impl Into<String>) -> Result<(), CategoryError> {
        self.title_fa = CategoryTitleFa::new(title)?;

        Ok(())
    }

    /// Changes the English title.
    pub fn change_title_en(&mut self, title: impl Into<String>) -> Result<(), CategoryError> {
        self.title_en = CategoryTitleEn::new(title)?;

        Ok(())
    }

    /// Changes the category slug.
    pub fn change_slug(&mut self, slug: impl Into<String>) -> Result<(), CategoryError> {
        self.slug = CategorySlug::new(slug)?;

        Ok(())
    }

    /// Changes the category description.
    ///
    /// The description is normalized the same way as on creation: it is
    /// trimmed, a blank description becomes `None`, and descriptions longer
    /// than the allowed maximum are rejected.
    pub fn change_description(&mut self, description: Option<String>) -> Result<(), CategoryError> {
        self.description = Self::normalize_description(description)?;

        Ok(())
    }

    /// Changes the category sort order.
    pub fn change_sort(&mut self, sort: i32) {
        self.sort = CategorySort::new(sort);
    }

    /// Updates any subset of the category's details.
    ///
    /// `None` means "leave unchanged".
    /// For description:
    /// - `None` means "leave unchanged".
    /// - `Some(None)` means "clear the description".
    /// - `Some(Some(value))` means "set a new description".
    ///
    /// All value objects — and the normalized description — are constructed
    /// before any field is changed. Therefore, if validation fails, the
    /// category remains unchanged.
    pub fn update(&mut self, changes: CategoryUpdate) -> Result<(), CategoryError> {
        let title_fa = changes.title_fa.map(CategoryTitleFa::new).transpose()?;
        let title_en = changes.title_en.map(CategoryTitleEn::new).transpose()?;
        let slug = changes.slug.map(CategorySlug::new).transpose()?;
        let description = changes
            .description
            .map(Self::normalize_description)
            .transpose()?;
        let sort = changes.sort.map(CategorySort::new);
        let product_type_id = changes.product_type_id;

        if let Some(title_fa) = title_fa {
            self.title_fa = title_fa;
        }

        if let Some(title_en) = title_en {
            self.title_en = title_en;
        }

        if let Some(slug) = slug {
            self.slug = slug;
        }

        if let Some(description) = description {
            self.description = description;
        }

        if let Some(sort) = sort {
            self.sort = sort;
        }

        if let Some(product_type_id) = product_type_id {
            self.product_type_id = product_type_id;
        }

        Ok(())
    }

    /// Changes the category parent.
    pub fn change_parent(
        &mut self,
        new_parent_id: Option<CategoryId>,
    ) -> Result<(), CategoryError> {
        Self::ensure_not_self_parent(self.id, new_parent_id)?;

        self.parent_id = new_parent_id;

        Ok(())
    }

    pub fn id(&self) -> CategoryId {
        self.id
    }

    pub fn title_fa(&self) -> &CategoryTitleFa {
        &self.title_fa
    }

    pub fn title_en(&self) -> &CategoryTitleEn {
        &self.title_en
    }

    pub fn slug(&self) -> &CategorySlug {
        &self.slug
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn sort(&self) -> CategorySort {
        self.sort
    }

    pub fn parent_id(&self) -> Option<CategoryId> {
        self.parent_id
    }

    /// The product type associated with this category, if any. It is
    /// informational: it declares which attributes products in this
    /// category are expected to carry (see the category attribute
    /// filters), but products keep their own product type.
    pub fn product_type_id(&self) -> Option<ProductTypeId> {
        self.product_type_id
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    /// The version this aggregate was loaded with. The repository uses it
    /// for optimistic locking: a mutation only applies while the stored
    /// row still carries this timestamp, and the repository itself stamps
    /// the new `updated_at`.
    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}
