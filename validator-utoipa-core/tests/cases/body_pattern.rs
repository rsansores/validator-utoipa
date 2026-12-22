/// A phone number.
#[validated_schema]
#[derive(Debug, Deserialize)]
pub struct PhoneRequest {
    /// The number, in E.164.
    #[pattern(r"^\+[1-9][0-9]{7,14}$")]
    pub number: String,
    /// The extension, if any.
    #[pattern(r"^[0-9]{1,6}$")]
    #[validate(length(max = 6))]
    pub extension: Option<String>,
    /// A field named by a keyword.
    #[pattern(r"^[a-z]+$")]
    pub r#type: String,
}
