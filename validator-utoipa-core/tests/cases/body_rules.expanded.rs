#[derive(::validator::Validate, ::utoipa::ToSchema)]
/// A product, as a form creates it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProductRequest {
    /// The product's name.
    #[validate(length(min = 1, max = 120))]
    #[schema(min_length = 1, max_length = 120)]
    pub name: String,
    /// What the product is, for a person.
    #[validate(length(max = 2000))]
    #[schema(max_length = 2000)]
    pub description: Option<String>,
    /// Litres per unit.
    #[validate(range(min = 0.0, max = 100_000.0))]
    #[schema(minimum = 0.0, maximum = 100_000.0)]
    pub litres: Option<f64>,
    /// Units in stock, a negative count owed.
    #[validate(range(min = -10, max = 500))]
    #[schema(minimum = -10, maximum = 500)]
    pub stock: i64,
    /// Degrees Celsius, above absolute zero.
    #[validate(range(exclusive_min = -273.15, exclusive_max = 1000.0))]
    #[schema(exclusive_minimum = -273.15, exclusive_maximum = 1000.0)]
    pub temperature: f64,
    /// Who answers for it.
    #[validate(email, length(max = 254))]
    #[schema(max_length = 254, format = Email)]
    pub contact: String,
    /// Where it is described.
    #[validate(url)]
    #[schema(format = "uri")]
    pub page: Option<String>,
    /// Its labels.
    #[validate(length(min = 1, max = 10, code = "too_many_labels"), nested)]
    #[schema(min_items = 1, max_items = 10)]
    pub labels: Vec<LabelRequest>,
    /// Its code, exactly six characters.
    #[validate(length(equal = 6, message = "six characters"))]
    #[schema(min_length = 6, max_length = 6)]
    pub code: String,
    /// Checked by a function of the application's.
    #[validate(custom(function = check_sku), length(max = 40))]
    #[schema(max_length = 40)]
    pub sku: String,
    /// Not checked at all.
    pub notes: Option<String>,
}
