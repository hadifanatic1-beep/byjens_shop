use super::value_objects::{
    AttributeOptionCode, AttributeOptionId, AttributeOptionTitleEn, AttributeOptionTitleFa,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeOption {
    id: AttributeOptionId,
    code: AttributeOptionCode,
    title_fa: AttributeOptionTitleFa,
    title_en: AttributeOptionTitleEn,
    sort_order: i32,
    is_active: bool,
}

impl AttributeOption {
    pub(crate) fn new(
        id: AttributeOptionId,
        code: AttributeOptionCode,
        title_fa: AttributeOptionTitleFa,
        title_en: AttributeOptionTitleEn,
        sort_order: i32,
    ) -> Self {
        Self {
            id,
            code,
            title_fa,
            title_en,
            sort_order,
            is_active: true,
        }
    }

    pub(crate) fn reconstitute(
        id: AttributeOptionId,
        code: AttributeOptionCode,
        title_fa: AttributeOptionTitleFa,
        title_en: AttributeOptionTitleEn,
        sort_order: i32,
        is_active: bool,
    ) -> Self {
        Self {
            id,
            code,
            title_fa,
            title_en,
            sort_order,
            is_active,
        }
    }

    pub(crate) fn update_details(
        &mut self,
        title_fa: Option<AttributeOptionTitleFa>,
        title_en: Option<AttributeOptionTitleEn>,
    ) {
        if let Some(title_fa) = title_fa {
            self.title_fa = title_fa;
        }

        if let Some(title_en) = title_en {
            self.title_en = title_en;
        }
    }

    pub(crate) fn change_status(&mut self, is_active: bool) {
        self.is_active = is_active;
    }

    pub(crate) fn change_sort_order(&mut self, sort_order: i32) {
        self.sort_order = sort_order;
    }

    pub fn id(&self) -> AttributeOptionId {
        self.id
    }

    pub fn code(&self) -> &AttributeOptionCode {
        &self.code
    }

    pub fn title_fa(&self) -> &AttributeOptionTitleFa {
        &self.title_fa
    }

    pub fn title_en(&self) -> &AttributeOptionTitleEn {
        &self.title_en
    }

    pub fn sort_order(&self) -> i32 {
        self.sort_order
    }

    pub fn is_active(&self) -> bool {
        self.is_active
    }
}
