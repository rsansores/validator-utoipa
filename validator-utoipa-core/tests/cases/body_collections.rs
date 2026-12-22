/// What `length` counts on collections: a sequence's items, published as
/// `min_items` / `max_items` through `Option`, a smart pointer and a wrapper;
/// a map's entries, not published.
#[validated_schema]
#[derive(Debug, Deserialize)]
pub struct TagsRequest {
    /// Optional tags.
    #[validate(length(min = 1, max = 3))]
    pub tags: Option<Vec<String>>,
    /// Labels, each once.
    #[validate(length(max = 5))]
    pub labels: HashSet<String>,
    /// Ordered labels.
    #[validate(length(max = 5))]
    pub ordered: std::collections::BTreeSet<String>,
    /// A fixed run of bytes.
    #[validate(length(equal = 4))]
    pub bytes: [u8; 4],
    /// Tags an edit replaces, clears or leaves.
    #[validate(length(max = 10))]
    pub aliases: Patch<Vec<String>>,
    /// A wrapper of text.
    #[validate(length(max = 20))]
    pub nickname: Patch<String>,
    /// Attributes, bounded by count but not published.
    #[validate(length(max = 10))]
    pub attributes: HashMap<String, String>,
    /// Boxed codes.
    #[validate(length(max = 3))]
    pub codes: Box<Vec<String>>,
    /// Shared names.
    #[validate(length(min = 1))]
    pub names: std::sync::Arc<[String]>,
    /// Borrowed or owned keys.
    #[validate(length(max = 4))]
    pub keys: Cow<'static, [String]>,
    /// Borrowed or owned text.
    #[validate(length(max = 40))]
    pub note: Cow<'static, str>,
}
