/// An edit of a customer.
#[validated_schema]
#[derive(Debug, Deserialize)]
pub struct EditCustomerRequest {
    /// The customer's name.
    ///
    /// As it is printed.
    #[validate(length(min = 1, max = 200))]
    pub name: Patch<String>,
    pub nickname: Patch<String>,
    /// When the customer was last seen.
    #[serde(default = "Patch::default")]
    pub seen_at: app::patch::Patch<DateTime<Utc>>,
    /// Where the customer is.
    pub address: Omittable<AddressRequest>,
    /// Where the customer is billed, by the application's own rule.
    #[validate(custom(function = check_billing))]
    #[serde(default)]
    pub billing: Omittable<AddressRequest>,
    /// A page size in a body is left as it is written.
    pub page_size: PageSize,
}
