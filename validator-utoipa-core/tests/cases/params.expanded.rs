#[derive(::validator::Validate, ::utoipa::IntoParams)]
/// A page of customers.
#[derive(Debug, Deserialize)]
#[into_params(parameter_in = Query)]
pub struct CustomerListParams {
    /// Which page, from zero.
    #[validate(range(min = 0, max = 1_000_000))]
    #[param(minimum = 0, maximum = 1_000_000)]
    pub page: i64,
    /// How many rows.
    #[param(inline)]
    #[validate(range(min = ::app::pagination::PAGE_SIZE_MIN))]
    #[serde(default)]
    pub page_size: PageSize<50>,
    /// Words the name holds.
    #[validate(length(max = 200))]
    #[param(max_length = 200)]
    pub search: Option<String>,
    /// Customers of one code.
    #[validate(
        regex(
            path = *{static
            PATTERN:::std::sync::LazyLock<::regex::Regex>= ::std::sync::LazyLock::new(
                ||::regex::Regex::new(r"^[A-Z]{3}$").expect(r"^[A-Z]{3}$")
            );&PATTERN}
        )
    )]
    #[param(pattern = r"^[A-Z]{3}$")]
    pub code: Option<String>,
    /// A patch in a query is left as it is written.
    pub nickname: Patch<String>,
}
