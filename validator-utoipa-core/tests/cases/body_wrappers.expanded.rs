#[derive(::validator::Validate, ::utoipa::ToSchema)]
/// An edit of a customer.
#[derive(Debug, Deserialize)]
pub struct EditCustomerRequest {
    /// The customer's name.
    ///
    /// As it is printed.
    #[validate(length(min = 1, max = 200))]
    #[schema(min_length = 1, max_length = 200)]
    ///
    /// Absent leaves the stored value as it is; `null` clears it; a value replaces it.
    #[schema(value_type = Option<String>)]
    #[serde(default)]
    pub name: Patch<String>,
    /// Absent leaves the stored value as it is; `null` clears it; a value replaces it.
    #[schema(value_type = Option<String>)]
    #[serde(default)]
    pub nickname: Patch<String>,
    /// When the customer was last seen.
    #[serde(default = "Patch::default")]
    ///
    /// Absent leaves the stored value as it is; `null` clears it; a value replaces it.
    #[schema(value_type = Option<DateTime<Utc>>)]
    pub seen_at: app::patch::Patch<DateTime<Utc>>,
    /// Where the customer is.
    #[schema(value_type = AddressRequest)]
    #[validate(nested)]
    #[serde(default)]
    pub address: Omittable<AddressRequest>,
    /// Where the customer is billed, by the application's own rule.
    #[validate(custom(function = check_billing))]
    #[serde(default)]
    #[schema(value_type = AddressRequest)]
    pub billing: Omittable<AddressRequest>,
    /// A page size in a body is left as it is written.
    pub page_size: PageSize,
}
