use super::error::OrderDomainError;

const NAME_MAX: usize = 80;
const EMAIL_MAX: usize = 254;
const PHONE_MAX: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuyerSnapshot {
    first_name: String,
    last_name: String,
    phone: String,
    email: Option<String>,
}

impl BuyerSnapshot {
    pub fn new(
        first_name: impl Into<String>,
        last_name: impl Into<String>,
        phone: impl Into<String>,
        email: Option<String>,
    ) -> std::result::Result<Self, OrderDomainError> {
        let first_name = first_name.into().trim().to_owned();
        let last_name = last_name.into().trim().to_owned();
        let phone = phone.into().trim().to_owned();
        let email = email
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty());

        if first_name.is_empty()
            || first_name.chars().count() > NAME_MAX
            || last_name.is_empty()
            || last_name.chars().count() > NAME_MAX
        {
            return Err(OrderDomainError::InvalidBuyerName);
        }
        if phone.is_empty() || phone.chars().count() > PHONE_MAX {
            return Err(OrderDomainError::InvalidBuyerPhone);
        }
        if email.as_ref().is_some_and(|value| {
            value.len() > EMAIL_MAX
                || !value.contains('@')
                || value.starts_with('@')
                || value.ends_with('@')
        }) {
            return Err(OrderDomainError::InvalidBuyerEmail);
        }

        Ok(Self {
            first_name,
            last_name,
            phone,
            email,
        })
    }

    pub fn first_name(&self) -> &str {
        &self.first_name
    }

    pub fn last_name(&self) -> &str {
        &self.last_name
    }

    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }

    pub fn phone(&self) -> &str {
        &self.phone
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }
}
