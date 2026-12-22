/// A product, as a form creates it.
#[validated_schema]
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProductRequest {
    /// The product's name.
    #[validate(length(min = 1, max = 120))]
    pub name: String,
    /// What the product is, for a person.
    #[validate(length(max = 2000))]
    pub description: Option<String>,
    /// Litres per unit.
    #[validate(range(min = 0.0, max = 100_000.0))]
    pub litres: Option<f64>,
    /// Units in stock.
    #[validate(range(min = MIN_STOCK, max = MAX_STOCK))]
    pub stock: i64,
    /// Who answers for it.
    #[validate(email, length(max = 254))]
    pub contact: String,
    /// Where it is described.
    #[validate(url)]
    pub page: Option<String>,
    /// Its labels.
    #[validate(length(min = 1, max = 10, code = "too_many_labels"), nested)]
    pub labels: Vec<LabelRequest>,
    /// Its code, exactly six characters.
    #[validate(length(equal = 6, message = "six characters"))]
    pub code: String,
    /// Checked by a function of the application's.
    #[validate(custom(function = check_sku), length(max = 40))]
    pub sku: String,
    /// Not checked at all.
    pub notes: Option<String>,
}
