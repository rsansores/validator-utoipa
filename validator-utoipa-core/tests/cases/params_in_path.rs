/// The customer a request is for.
#[validated_params]
#[into_params(parameter_in = Path)]
#[derive(Debug, Deserialize)]
pub struct CustomerPath {
    /// The customer's id.
    #[validate(range(min = 1))]
    pub id: i64,
}
