/// A page of customers.
#[validated_params]
#[derive(Debug, Deserialize)]
pub struct CustomerListParams {
    /// Which page, from zero.
    #[validate(range(min = 0, max = 1_000_000))]
    pub page: i64,
    /// How many rows.
    pub page_size: PageSize<50>,
    /// Words the name holds.
    #[validate(length(max = 200))]
    pub search: Option<String>,
    /// Customers of one code.
    #[pattern(r"^[A-Z]{3}$")]
    pub code: Option<String>,
    /// A patch in a query is left as it is written.
    pub nickname: Patch<String>,
}
