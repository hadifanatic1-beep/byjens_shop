use super::{
    category::Category,
    value_objects::{CategoryId, CategorySlug, CategoryTitleEn, CategoryTitleFa},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryDraft {
    id: CategoryId,
    title_fa: CategoryTitleFa,
    title_en: CategoryTitleEn,
    slug: CategorySlug,
    description: Option<String>,
    parent_id: Option<CategoryId>,
}

impl CategoryDraft {
    pub(super) fn new(
        id: CategoryId,
        title_fa: CategoryTitleFa,
        title_en: CategoryTitleEn,
        slug: CategorySlug,
        description: Option<String>,
        parent_id: Option<CategoryId>,
    ) -> Self {
        Self {
            id,
            title_fa,
            title_en,
            slug,
            description,
            parent_id,
        }
    }

    /// Completes the category by assigning its sort order.
    pub fn build(self, sort: i32) -> Category {
        Category::from_parts(
            self.id,
            self.title_fa,
            self.title_en,
            self.slug,
            self.description,
            sort,
            self.parent_id,
        )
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

    pub fn parent_id(&self) -> Option<CategoryId> {
        self.parent_id
    }
}
