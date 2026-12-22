#[doc(hidden)]
static __PATTERN_PHONEREQUEST_NUMBER: ::std::sync::LazyLock<::regex::Regex> = ::std::sync::LazyLock::new(||
::regex::Regex::new(r"^\+[1-9][0-9]{7,14}$").expect(r"^\+[1-9][0-9]{7,14}$"));
#[doc(hidden)]
static __PATTERN_PHONEREQUEST_EXTENSION: ::std::sync::LazyLock<::regex::Regex> = ::std::sync::LazyLock::new(||
::regex::Regex::new(r"^[0-9]{1,6}$").expect(r"^[0-9]{1,6}$"));
#[doc(hidden)]
static __PATTERN_PHONEREQUEST_TYPE: ::std::sync::LazyLock<::regex::Regex> = ::std::sync::LazyLock::new(||
::regex::Regex::new(r"^[a-z]+$").expect(r"^[a-z]+$"));
#[derive(::validator::Validate, ::utoipa::ToSchema)]
/// A phone number.
#[derive(Debug, Deserialize)]
pub struct PhoneRequest {
    /// The number, in E.164.
    #[validate(regex(path = *__PATTERN_PHONEREQUEST_NUMBER))]
    #[schema(pattern = r"^\+[1-9][0-9]{7,14}$")]
    pub number: String,
    /// The extension, if any.
    #[validate(length(max = 6))]
    #[validate(regex(path = *__PATTERN_PHONEREQUEST_EXTENSION))]
    #[schema(pattern = r"^[0-9]{1,6}$")]
    #[schema(max_length = 6)]
    pub extension: Option<String>,
    /// A field named by a keyword.
    #[validate(regex(path = *__PATTERN_PHONEREQUEST_TYPE))]
    #[schema(pattern = r"^[a-z]+$")]
    pub r#type: String,
}
