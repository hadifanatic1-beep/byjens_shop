use super::{
    category_draft::CategoryDraft,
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
    ) -> Result<Self, CategoryError> {
        Ok(Self::pre_build(title_fa, title_en, slug, description, parent_id)?.build(sort))
    }

    /// Prepares a category before assigning its sort order.
    pub fn pre_build(
        title_fa: impl Into<String>,
        title_en: impl Into<String>,
        slug: impl Into<String>,
        description: Option<String>,
        parent_id: Option<CategoryId>,
    ) -> Result<CategoryDraft, CategoryError> {
        let id = CategoryId::new();

        Self::ensure_not_self_parent(id, parent_id)?;

        let title_fa = CategoryTitleFa::new(title_fa)?;
        let title_en = CategoryTitleEn::new(title_en)?;
        let slug = CategorySlug::new(slug)?;

        Ok(CategoryDraft::new(
            id,
            title_fa,
            title_en,
            slug,
            description,
            parent_id,
        ))
    }

    /// Reconstitutes a category from persisted data.
    ///
    /// The value objects are already validated at this point.
    pub fn reconstitute(
        id: CategoryId,
        title_fa: CategoryTitleFa,
        title_en: CategoryTitleEn,
        slug: CategorySlug,
        description: Option<String>,
        sort: CategorySort,
        parent_id: Option<CategoryId>,
    ) -> Result<Self, CategoryError> {
        Self::ensure_not_self_parent(id, parent_id)?;

        Ok(Self::from_parts(
            id,
            title_fa,
            title_en,
            slug,
            description,
            sort.value(),
            parent_id,
        ))
    }

    pub(super) fn from_parts(
        id: CategoryId,
        title_fa: CategoryTitleFa,
        title_en: CategoryTitleEn,
        slug: CategorySlug,
        description: Option<String>,
        sort: i32,
        parent_id: Option<CategoryId>,
    ) -> Self {
        Self {
            id,
            title_fa,
            title_en,
            slug,
            description,
            sort: CategorySort::new(sort),
            parent_id,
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
    pub fn change_description(&mut self, description: Option<String>) {
        self.description = description;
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
    /// All value objects are constructed before any field is changed.
    /// Therefore, if validation fails, the category remains unchanged.
    pub fn update(&mut self, changes: CategoryUpdate) -> Result<(), CategoryError> {
        let title_fa = changes.title_fa.map(CategoryTitleFa::new).transpose()?;
        let title_en = changes.title_en.map(CategoryTitleEn::new).transpose()?;
        let slug = changes.slug.map(CategorySlug::new).transpose()?;
        let sort = changes.sort.map(CategorySort::new);

        if let Some(title_fa) = title_fa {
            self.title_fa = title_fa;
        }

        if let Some(title_en) = title_en {
            self.title_en = title_en;
        }

        if let Some(slug) = slug {
            self.slug = slug;
        }

        if let Some(description) = changes.description {
            self.description = description;
        }

        if let Some(sort) = sort {
            self.sort = sort;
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
}
