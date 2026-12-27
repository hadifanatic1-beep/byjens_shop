use std::collections::{HashMap, HashSet};

use crate::features::category::{
    application::CategoryTreeNode,
    domain::{Category, CategoryId},
};

pub struct CategoryTreeBuilder {
    categories: Vec<Category>,
}

#[derive(Debug, thiserror::Error)]
pub enum CategoryTreeBuilderError {
    #[error("Category with ID {0:?} was not found")]
    RootCategoryNotFound(CategoryId),

    #[error("Duplicate category ID found: {0:?}")]
    DuplicateCategoryId(CategoryId),

    #[error("Parent category {parent_id:?} not found for category {category_id:?}")]
    ParentNodeMissing {
        category_id: CategoryId,
        parent_id: CategoryId,
    },

    #[error("Circular hierarchy detected at category ID: {0:?}")]
    CircularHierarchy(CategoryId),
}

impl CategoryTreeBuilder {
    pub fn new(categories: Vec<Category>) -> Self {
        Self { categories }
    }

    /// Builds the complete category tree or a subtree.
    ///
    /// - `None`: Builds all category roots.
    /// - `Some(id)`: Builds the subtree starting from the requested category.
    ///
    /// When building a subtree, the selected root may have a parent
    /// outside the provided collection.
    pub fn build_tree(
        self,
        root_id: Option<CategoryId>,
    ) -> Result<Vec<CategoryTreeNode>, CategoryTreeBuilderError> {
        // 1. Index categories and reject duplicate IDs.
        let mut nodes = Self::index_categories(self.categories)?;

        // 2. Validate the requested root.
        if let Some(root_id) = root_id
            && !nodes.contains_key(&root_id)
        {
            return Err(CategoryTreeBuilderError::RootCategoryNotFound(root_id));
        }

        // 3. Validate parent references.
        Self::validate_parents(&nodes, root_id)?;

        // 4. Build parent-child relationships.
        let (children_by_parent, mut root_ids) = Self::index_children(&nodes);

        // 5. Select the roots to build.
        if let Some(root_id) = root_id {
            root_ids = vec![root_id];
        }

        // 7. Build the tree.
        let mut visited = HashSet::with_capacity(nodes.len());

        let mut tree = Vec::with_capacity(root_ids.len());

        for root_id in root_ids {
            let node = Self::build_node(root_id, &mut nodes, &children_by_parent, &mut visited)?;

            tree.push(node);
        }

        // 8. Detect disconnected cycles in full-tree mode.
        //
        // Every valid category in full-tree mode must be reachable
        // from an actual root. Remaining nodes belong to disconnected
        // components, which must be checked for cycles.
        if root_id.is_none() {
            while let Some(id) = nodes.keys().next().copied() {
                Self::build_node(id, &mut nodes, &children_by_parent, &mut visited)?;
            }
        }

        Ok(tree)
    }

    /// Creates an index of categories by their IDs.
    ///
    /// Duplicate IDs are rejected instead of silently overwriting
    /// previously indexed categories.
    fn index_categories(
        categories: Vec<Category>,
    ) -> Result<HashMap<CategoryId, CategoryTreeNode>, CategoryTreeBuilderError> {
        let mut nodes = HashMap::with_capacity(categories.len());

        for category in categories {
            let id = category.id();

            if nodes.contains_key(&id) {
                return Err(CategoryTreeBuilderError::DuplicateCategoryId(id));
            }

            let node = CategoryTreeNode {
                category,
                children: Vec::new(),
            };

            nodes.insert(id, node);
        }

        Ok(nodes)
    }

    /// Validates parent references.
    ///
    /// The selected subtree root is allowed to reference a parent
    /// outside the provided collection.
    ///
    /// Every other category must have its parent inside the collection.
    fn validate_parents(
        nodes: &HashMap<CategoryId, CategoryTreeNode>,
        root_id: Option<CategoryId>,
    ) -> Result<(), CategoryTreeBuilderError> {
        for (category_id, node) in nodes {
            if Some(*category_id) == root_id {
                continue;
            }

            if let Some(parent_id) = node.category.parent_id()
                && !nodes.contains_key(&parent_id)
            {
                return Err(CategoryTreeBuilderError::ParentNodeMissing {
                    category_id: *category_id,
                    parent_id,
                });
            }
        }

        Ok(())
    }

    /// Groups category IDs by their parent IDs.
    ///
    /// Categories without a parent are considered actual roots.
    /// Roots and siblings are ordered by sort value, then Persian title.
    fn index_children(
        nodes: &HashMap<CategoryId, CategoryTreeNode>,
    ) -> (HashMap<CategoryId, Vec<CategoryId>>, Vec<CategoryId>) {
        let mut children_by_parent: HashMap<CategoryId, Vec<CategoryId>> = HashMap::new();

        let mut root_ids = Vec::new();

        for (id, node) in nodes {
            match node.category.parent_id() {
                Some(parent_id) => {
                    children_by_parent.entry(parent_id).or_default().push(*id);
                }

                None => {
                    root_ids.push(*id);
                }
            }
        }

        let compare = |left: &CategoryId, right: &CategoryId| {
            let left = &nodes[left].category;
            let right = &nodes[right].category;

            left.sort()
                .value()
                .cmp(&right.sort().value())
                .then_with(|| left.title_fa().as_str().cmp(right.title_fa().as_str()))
        };

        root_ids.sort_by(compare);

        for child_ids in children_by_parent.values_mut() {
            child_ids.sort_by(compare);
        }

        (children_by_parent, root_ids)
    }

    /// Recursively builds a category node and all its descendants.
    ///
    /// A category must not be visited more than once.
    /// Encountering an already visited category indicates a cycle.
    fn build_node(
        id: CategoryId,
        nodes: &mut HashMap<CategoryId, CategoryTreeNode>,
        children_by_parent: &HashMap<CategoryId, Vec<CategoryId>>,
        visited: &mut HashSet<CategoryId>,
    ) -> Result<CategoryTreeNode, CategoryTreeBuilderError> {
        if !visited.insert(id) {
            return Err(CategoryTreeBuilderError::CircularHierarchy(id));
        }

        let mut node = nodes
            .remove(&id)
            .ok_or(CategoryTreeBuilderError::CircularHierarchy(id))?;

        let child_ids = children_by_parent.get(&id).cloned().unwrap_or_default();

        let mut children = Vec::with_capacity(child_ids.len());

        for child_id in child_ids {
            let child = Self::build_node(child_id, nodes, children_by_parent, visited)?;

            children.push(child);
        }

        node.children = children;

        Ok(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::features::category::domain::{
        Category, CategoryId,
        value_objects::{CategorySlug, CategorySort, CategoryTitleEn, CategoryTitleFa},
    };

    fn create_category(
        title_fa: &str,
        title_en: &str,
        slug: &str,
        sort: i32,
        parent_id: Option<CategoryId>,
    ) -> Category {
        Category::create(title_fa, title_en, slug, None, sort, parent_id, None).unwrap()
    }

    fn reconstitute_category(
        id: CategoryId,
        title_fa: &str,
        title_en: &str,
        slug: &str,
        sort: i32,
        parent_id: Option<CategoryId>,
    ) -> Category {
        Category::reconstitute(
            id,
            CategoryTitleFa::new(title_fa).unwrap(),
            CategoryTitleEn::new(title_en).unwrap(),
            CategorySlug::new(slug).unwrap(),
            None,
            CategorySort::new(sort),
            parent_id,
            None,
            chrono::Utc::now(),
            chrono::Utc::now(),
        )
        .unwrap()
    }

    #[test]
    fn should_build_tree_with_multiple_levels() {
        let root = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let root_id = root.id();

        let child = create_category("موبایل", "Mobile", "mobile", 1, Some(root_id));

        let child_id = child.id();

        let grandchild = create_category(
            "گوشی هوشمند",
            "Smartphones",
            "smartphones",
            1,
            Some(child_id),
        );

        let builder = CategoryTreeBuilder::new(vec![grandchild, root, child]);

        let tree = builder.build_tree(None).unwrap();

        assert_eq!(tree.len(), 1);

        assert_eq!(tree[0].category.title_en().as_str(), "Electronics");

        assert_eq!(tree[0].children.len(), 1);

        assert_eq!(tree[0].children[0].category.title_en().as_str(), "Mobile");

        assert_eq!(tree[0].children[0].children.len(), 1);

        assert_eq!(
            tree[0].children[0].children[0].category.title_en().as_str(),
            "Smartphones"
        );
    }

    #[test]
    fn should_return_empty_tree_when_categories_are_empty() {
        let builder = CategoryTreeBuilder::new(vec![]);

        let tree = builder.build_tree(None).unwrap();

        assert!(tree.is_empty());
    }

    #[test]
    fn should_build_multiple_root_categories() {
        let electronics = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let books = create_category("کتاب", "Books", "books", 2, None);

        let clothing = create_category("پوشاک", "Clothing", "clothing", 3, None);

        let builder = CategoryTreeBuilder::new(vec![electronics, clothing, books]);

        let tree = builder.build_tree(None).unwrap();

        assert_eq!(tree.len(), 3);
    }

    #[test]
    fn should_build_subtree_from_requested_root() {
        let root = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let root_id = root.id();

        let child = create_category("موبایل", "Mobile", "mobile", 1, Some(root_id));

        let child_id = child.id();

        let grandchild = create_category(
            "گوشی هوشمند",
            "Smartphones",
            "smartphones",
            1,
            Some(child_id),
        );

        let unrelated = create_category("کتاب", "Books", "books", 1, None);

        let builder = CategoryTreeBuilder::new(vec![root, child, grandchild, unrelated]);

        let tree = builder.build_tree(Some(root_id)).unwrap();

        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].category.id(), root_id);
        assert_eq!(tree[0].children.len(), 1);

        assert_eq!(tree[0].children[0].category.title_en().as_str(), "Mobile");
    }

    #[test]
    fn should_return_parent_node_missing_when_parent_does_not_exist() {
        let missing_parent_id = CategoryId::new();

        let child = create_category("موبایل", "Mobile", "mobile", 1, Some(missing_parent_id));

        let child_id = child.id();

        let builder = CategoryTreeBuilder::new(vec![child]);

        let result = builder.build_tree(None);

        assert!(matches!(
            result,
            Err(CategoryTreeBuilderError::ParentNodeMissing {
                category_id,
                parent_id,
            })
            if category_id == child_id
                && parent_id == missing_parent_id
        ));
    }

    #[test]
    fn should_sort_root_categories_by_sort_value() {
        let electronics = create_category("الکترونیک", "Electronics", "electronics", 3, None);

        let books = create_category("کتاب", "Books", "books", 1, None);

        let clothing = create_category("پوشاک", "Clothing", "clothing", 2, None);

        let builder = CategoryTreeBuilder::new(vec![electronics, clothing, books]);

        let tree = builder.build_tree(None).unwrap();

        let titles: Vec<&str> = tree
            .iter()
            .map(|node| node.category.title_en().as_str())
            .collect();

        assert_eq!(titles, vec!["Books", "Clothing", "Electronics"]);
    }

    #[test]
    fn should_sort_categories_with_same_sort_by_title_fa() {
        let electronics = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let books = create_category("کتاب", "Books", "books", 1, None);

        let clothing = create_category("پوشاک", "Clothing", "clothing", 1, None);

        let builder = CategoryTreeBuilder::new(vec![electronics, clothing, books]);

        let tree = builder.build_tree(None).unwrap();

        let titles: Vec<&str> = tree
            .iter()
            .map(|node| node.category.title_fa().as_str())
            .collect();

        assert_eq!(titles, vec!["الکترونیک", "پوشاک", "کتاب"]);
    }

    #[test]
    fn should_sort_children_by_sort_value() {
        let root = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let root_id = root.id();

        let phones = create_category("موبایل", "Mobile", "mobile", 3, Some(root_id));

        let laptops = create_category("لپ‌تاپ", "Laptops", "laptops", 1, Some(root_id));

        let tablets = create_category("تبلت", "Tablets", "tablets", 2, Some(root_id));

        let builder = CategoryTreeBuilder::new(vec![root, phones, tablets, laptops]);

        let tree = builder.build_tree(None).unwrap();

        let children: Vec<&str> = tree[0]
            .children
            .iter()
            .map(|node| node.category.title_en().as_str())
            .collect();

        assert_eq!(children, vec!["Laptops", "Tablets", "Mobile"]);
    }

    #[test]
    fn should_build_subtree_when_root_has_parent_outside_subtree() {
        let parent = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let root = create_category("موبایل", "Mobile", "mobile", 1, Some(parent.id()));

        let root_id = root.id();

        let child = create_category(
            "گوشی هوشمند",
            "Smartphones",
            "smartphones",
            1,
            Some(root_id),
        );

        let tree = CategoryTreeBuilder::new(vec![root, child])
            .build_tree(Some(root_id))
            .unwrap();

        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].category.id(), root_id);
        assert_eq!(tree[0].children.len(), 1);

        assert_eq!(
            tree[0].children[0].category.title_en().as_str(),
            "Smartphones"
        );
    }

    #[test]
    fn should_return_circular_hierarchy_when_cycle_exists() {
        let first_id = CategoryId::new();
        let second_id = CategoryId::new();

        let first = reconstitute_category(first_id, "اول", "First", "first", 1, Some(second_id));

        let second = reconstitute_category(second_id, "دوم", "Second", "second", 1, Some(first_id));

        let builder = CategoryTreeBuilder::new(vec![first, second]);

        let result = builder.build_tree(Some(first_id));

        assert!(matches!(
            result,
            Err(CategoryTreeBuilderError::CircularHierarchy(id))
                if id == first_id
        ));
    }

    #[test]
    fn should_detect_cycle_in_disconnected_component() {
        let first_id = CategoryId::new();
        let second_id = CategoryId::new();

        let first = reconstitute_category(first_id, "اول", "First", "first", 1, Some(second_id));

        let second = reconstitute_category(second_id, "دوم", "Second", "second", 1, Some(first_id));

        let result = CategoryTreeBuilder::new(vec![first, second]).build_tree(None);

        assert!(matches!(
            result,
            Err(CategoryTreeBuilderError::CircularHierarchy(_))
        ));
    }

    #[test]
    fn should_return_root_not_found_when_requested_root_does_not_exist() {
        let category = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let missing_root_id = CategoryId::new();

        let result = CategoryTreeBuilder::new(vec![category]).build_tree(Some(missing_root_id));

        assert!(matches!(
            result,
            Err(CategoryTreeBuilderError::RootCategoryNotFound(id))
                if id == missing_root_id
        ));
    }

    #[test]
    fn should_reject_duplicate_category_ids() {
        let id = CategoryId::new();

        let first = reconstitute_category(id, "الکترونیک", "Electronics", "electronics", 1, None);

        let second = reconstitute_category(id, "کتاب", "Books", "books", 2, None);

        let result = CategoryTreeBuilder::new(vec![first, second]).build_tree(None);

        assert!(matches!(
            result,
            Err(CategoryTreeBuilderError::DuplicateCategoryId(found_id))
                if found_id == id
        ));
    }
}
