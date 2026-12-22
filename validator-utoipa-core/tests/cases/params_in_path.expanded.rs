#[derive(::validator::Validate, ::utoipa::IntoParams)]
/// The customer a request is for.
#[into_params(parameter_in = Path)]
#[derive(Debug, Deserialize)]
pub struct CustomerPath {
    /// The customer's id.
    #[validate(range(min = 1))]
    #[param(minimum = 1)]
    pub id: i64,
}
