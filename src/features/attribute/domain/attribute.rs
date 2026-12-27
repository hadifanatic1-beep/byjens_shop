use chrono::{DateTime, Utc};

use super::{
    attribute_option::AttributeOption,
    error::AttributeError,
    value_objects::{
        AttributeCode, AttributeDataType, AttributeId, AttributeOptionCode, AttributeOptionId,
        AttributeOptionTitleEn, AttributeOptionTitleFa, AttributeStatus, AttributeTitleEn,
        AttributeTitleFa, AttributeUnit,
    },
};

const DESCRIPTION_MAX_LENGTH: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    id: AttributeId,
    code: AttributeCode,

    title_fa: AttributeTitleFa,
    title_en: AttributeTitleEn,
    description: Option<String>,

    data_type: AttributeDataType,
    unit: Option<AttributeUnit>,

    options: Vec<AttributeOption>,

    status: AttributeStatus,

    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Attribute {
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        id: AttributeId,
        code: AttributeCode,
        title_fa: AttributeTitleFa,
        title_en: AttributeTitleEn,
        description: Option<String>,
        data_type: AttributeDataType,
        unit: Option<AttributeUnit>,
        now: DateTime<Utc>,
    ) -> Result<Self, AttributeError> {
        Self::validate_unit(data_type, unit.as_ref())?;
        let description = Self::normalize_description(description)?;

        Ok(Self {
            id,
            code,
            title_fa,
            title_en,
            description,
            data_type,
            unit,
            options: Vec::new(),
            status: AttributeStatus::Draft,
            created_at: now,
            updated_at: now,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: AttributeId,
        code: AttributeCode,
        title_fa: AttributeTitleFa,
        title_en: AttributeTitleEn,
        description: Option<String>,
        data_type: AttributeDataType,
        unit: Option<AttributeUnit>,
        options: Vec<AttributeOption>,
        status: AttributeStatus,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, AttributeError> {
        if created_at > updated_at {
            return Err(AttributeError::InvalidStoredTimestamps);
        }

        if data_type.is_multiple() && status == AttributeStatus::Active {
            return Err(AttributeError::MultiSelectNotSupported);
        }

        Self::validate_unit(data_type, unit.as_ref())?;

        Self::validate_description(description.as_deref())?;

        Self::validate_options(data_type, status, &options)?;

        let mut options = options;
        options.sort_by_key(|option| option.sort_order());

        Ok(Self {
            id,
            code,
            title_fa,
            title_en,
            description,
            data_type,
            unit,
            options,
            status,
            created_at,
            updated_at,
        })
    }

    // --------------------------------------------------
    // Details
    // --------------------------------------------------

    pub fn update_details(
        &mut self,
        title_fa: Option<AttributeTitleFa>,
        title_en: Option<AttributeTitleEn>,
        description: Option<Option<String>>,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        // `None` means "leave the description unchanged"; `Some(None)` means
        // "clear the description"; `Some(Some(value))` means "set it".
        // `normalize_description` turns a blank value into `None`, so
        // `Some(None)` and `Some(Some(""))` both clear the field while a plain
        // `None` stays "unchanged".
        let description_change = match description {
            Some(value) => Some(Self::normalize_description(value)?),
            None => None,
        };

        if let Some(title_fa) = title_fa {
            self.title_fa = title_fa;
        }

        if let Some(title_en) = title_en {
            self.title_en = title_en;
        }

        if let Some(description_change) = description_change {
            self.description = description_change;
        }

        self.updated_at = now;

        Ok(())
    }

    pub fn update_titles(
        &mut self,
        title_fa: AttributeTitleFa,
        title_en: AttributeTitleEn,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        self.title_fa = title_fa;
        self.title_en = title_en;
        self.updated_at = now;

        Ok(())
    }

    pub fn update_description(
        &mut self,
        description: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        self.description = Self::normalize_description(description)?;
        self.updated_at = now;

        Ok(())
    }

    pub fn change_unit(
        &mut self,
        unit: Option<AttributeUnit>,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_draft()?;
        self.validate_update_time(now)?;

        Self::validate_unit(self.data_type, unit.as_ref())?;

        self.unit = unit;
        self.updated_at = now;

        Ok(())
    }

    // --------------------------------------------------
    // Options
    // --------------------------------------------------

    pub fn add_option(
        &mut self,
        id: AttributeOptionId,
        code: AttributeOptionCode,
        title_fa: AttributeOptionTitleFa,
        title_en: AttributeOptionTitleEn,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        if !self.data_type.supports_options() {
            return Err(AttributeError::OptionsNotSupported);
        }

        if self.options.iter().any(|option| option.id() == id) {
            return Err(AttributeError::DuplicateOptionId);
        }

        if self.options.iter().any(|option| option.code() == &code) {
            return Err(AttributeError::DuplicateOptionCode);
        }

        let sort_order = self.next_sort_order()?;

        let option = AttributeOption::new(id, code, title_fa, title_en, sort_order);

        self.options.push(option);
        self.updated_at = now;

        Ok(())
    }

    pub fn update_option(
        &mut self,
        id: AttributeOptionId,
        title_fa: Option<AttributeOptionTitleFa>,
        title_en: Option<AttributeOptionTitleEn>,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        if title_fa.is_none() && title_en.is_none() {
            return Ok(());
        }

        let option = self.find_option_mut(id)?;

        option.update_details(title_fa, title_en);

        self.updated_at = now;

        Ok(())
    }

    pub fn activate_option(
        &mut self,
        id: AttributeOptionId,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        let option = self.find_option_mut(id)?;

        if option.is_active() {
            return Err(AttributeError::OptionAlreadyActive);
        }

        option.change_status(true);
        self.updated_at = now;

        Ok(())
    }

    pub fn deactivate_option(
        &mut self,
        id: AttributeOptionId,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        let index = self
            .options
            .iter()
            .position(|option| option.id() == id)
            .ok_or(AttributeError::OptionNotFound)?;

        if !self.options[index].is_active() {
            return Err(AttributeError::OptionAlreadyInactive);
        }

        if self.status == AttributeStatus::Active
            && self.data_type.supports_options()
            && self.active_options_count() <= 1
        {
            return Err(AttributeError::NoActiveOptions);
        }

        self.options[index].change_status(false);
        self.updated_at = now;

        Ok(())
    }

    pub fn reorder_options(
        &mut self,
        option_id: AttributeOptionId,
        new_position: i32,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        let current_index = self
            .options
            .iter()
            .position(|option| option.id() == option_id)
            .ok_or(AttributeError::OptionNotFound)?;

        let max_position = self.options.len() as i32;

        if !(1..=max_position).contains(&new_position) {
            return Err(AttributeError::InvalidSortPosition);
        }

        let new_index = (new_position - 1) as usize;

        if current_index == new_index {
            return Ok(());
        }

        let option = self.options.remove(current_index);
        self.options.insert(new_index, option);

        for (index, option) in self.options.iter_mut().enumerate() {
            option.change_sort_order((index + 1) as i32);
        }

        self.updated_at = now;

        Ok(())
    }

    // --------------------------------------------------
    // Lifecycle
    // --------------------------------------------------

    pub fn activate(&mut self, now: DateTime<Utc>) -> Result<(), AttributeError> {
        self.ensure_draft()?;
        self.validate_update_time(now)?;

        if self.data_type.is_multiple() {
            return Err(AttributeError::MultiSelectNotSupported);
        }

        if self.data_type.supports_options() && self.active_options_count() == 0 {
            return Err(AttributeError::NoActiveOptions);
        }

        self.status = AttributeStatus::Active;
        self.updated_at = now;

        Ok(())
    }

    pub fn archive(&mut self, now: DateTime<Utc>) -> Result<(), AttributeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        self.status = AttributeStatus::Archived;
        self.updated_at = now;

        Ok(())
    }

    // --------------------------------------------------
    // Private helpers
    // --------------------------------------------------

    fn validate_unit(
        data_type: AttributeDataType,
        unit: Option<&AttributeUnit>,
    ) -> Result<(), AttributeError> {
        if unit.is_some() && !data_type.supports_unit() {
            return Err(AttributeError::UnitNotSupported);
        }

        Ok(())
    }

    fn normalize_description(
        description: Option<String>,
    ) -> Result<Option<String>, AttributeError> {
        let description = description
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        if description
            .as_ref()
            .is_some_and(|value| value.chars().count() > DESCRIPTION_MAX_LENGTH)
        {
            return Err(AttributeError::DescriptionTooLong);
        }

        Ok(description)
    }

    fn ensure_not_archived(&self) -> Result<(), AttributeError> {
        if self.status == AttributeStatus::Archived {
            return Err(AttributeError::Archived);
        }

        Ok(())
    }

    fn ensure_draft(&self) -> Result<(), AttributeError> {
        match self.status {
            AttributeStatus::Draft => Ok(()),
            AttributeStatus::Active => Err(AttributeError::NotDraft),
            AttributeStatus::Archived => Err(AttributeError::Archived),
        }
    }

    fn find_option_mut(
        &mut self,
        id: AttributeOptionId,
    ) -> Result<&mut AttributeOption, AttributeError> {
        self.options
            .iter_mut()
            .find(|option| option.id() == id)
            .ok_or(AttributeError::OptionNotFound)
    }

    fn active_options_count(&self) -> usize {
        self.options
            .iter()
            .filter(|option| option.is_active())
            .count()
    }

    fn validate_options(
        data_type: AttributeDataType,
        status: AttributeStatus,
        options: &[AttributeOption],
    ) -> Result<(), AttributeError> {
        if !data_type.supports_options() && !options.is_empty() {
            return Err(AttributeError::OptionsNotSupported);
        }

        let mut ids = std::collections::HashSet::new();
        let mut codes = std::collections::HashSet::new();
        let mut sort_orders = std::collections::HashSet::new();

        for option in options {
            if !ids.insert(option.id()) {
                return Err(AttributeError::DuplicateOptionId);
            }

            if !codes.insert(option.code()) {
                return Err(AttributeError::DuplicateOptionCode);
            }

            if option.sort_order() < 1 {
                return Err(AttributeError::InvalidOptionSortOrder);
            }

            if !sort_orders.insert(option.sort_order()) {
                return Err(AttributeError::DuplicateOptionSortOrder);
            }
        }

        if status == AttributeStatus::Active
            && data_type.supports_options()
            && !options.iter().any(|option| option.is_active())
        {
            return Err(AttributeError::NoActiveOptions);
        }

        Ok(())
    }

    fn validate_description(description: Option<&str>) -> Result<(), AttributeError> {
        if description.is_some_and(|value| {
            value.is_empty()
                || value.trim() != value
                || value.chars().count() > DESCRIPTION_MAX_LENGTH
        }) {
            return Err(AttributeError::InvalidStoredDescription);
        }

        Ok(())
    }

    fn validate_update_time(&self, now: DateTime<Utc>) -> Result<(), AttributeError> {
        if now < self.updated_at {
            return Err(AttributeError::InvalidOperationTimestamp);
        }

        Ok(())
    }

    fn next_sort_order(&self) -> Result<i32, AttributeError> {
        self.options
            .iter()
            .map(|option| option.sort_order())
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(AttributeError::OptionSortOrderOverflow)
    }

    // --------------------------------------------------
    // Getters
    // --------------------------------------------------

    pub fn id(&self) -> AttributeId {
        self.id
    }

    pub fn code(&self) -> &AttributeCode {
        &self.code
    }

    pub fn title_fa(&self) -> &AttributeTitleFa {
        &self.title_fa
    }

    pub fn title_en(&self) -> &AttributeTitleEn {
        &self.title_en
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn data_type(&self) -> AttributeDataType {
        self.data_type
    }

    pub fn unit(&self) -> Option<&AttributeUnit> {
        self.unit.as_ref()
    }

    pub fn options(&self) -> &[AttributeOption] {
        &self.options
    }

    pub fn status(&self) -> AttributeStatus {
        self.status
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}
