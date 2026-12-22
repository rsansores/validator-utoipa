#[derive(::validator::Validate, ::utoipa::ToSchema)]
/// A phone number.
#[derive(Debug, Deserialize)]
pub struct PhoneRequest {
    /// The number, in E.164.
    #[validate(
        regex(
            path = *{static
            PATTERN:::std::sync::LazyLock<::regex::Regex>= ::std::sync::LazyLock::new(
                ||::regex::Regex::new(
                    r"^\+[1-9][0-9]{7,14}$"
                ).expect(r"^\+[1-9][0-9]{7,14}$")
            );&PATTERN}
        )
    )]
    #[schema(pattern = r"^\+[1-9][0-9]{7,14}$")]
    pub number: String,
    /// The extension, if any.
    #[validate(length(max = 6))]
    #[validate(
        regex(
            path = *{static
            PATTERN:::std::sync::LazyLock<::regex::Regex>= ::std::sync::LazyLock::new(
                ||::regex::Regex::new(r"^[0-9]{1,6}$").expect(r"^[0-9]{1,6}$")
            );&PATTERN}
        )
    )]
    #[schema(pattern = r"^[0-9]{1,6}$")]
    #[schema(max_length = 6)]
    pub extension: Option<String>,
    /// A field named by a keyword.
    #[validate(
        regex(
            path = *{static
            PATTERN:::std::sync::LazyLock<::regex::Regex>= ::std::sync::LazyLock::new(
                ||::regex::Regex::new(r"^[a-z]+$").expect(r"^[a-z]+$")
            );&PATTERN}
        )
    )]
    #[schema(pattern = r"^[a-z]+$")]
    pub r#type: String,
}
