//! Request types holding the application's wrappers, through its own
//! attributes: what each field publishes, and what is enforced.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::{IntoParams, PartialSchema};
use validator::Validate;
use wrappers_example::{validated_params, validated_schema, Omittable, PageSize, Patch};

/// A place's name.
#[validated_schema]
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaceRequest {
    /// What the place is called.
    #[validate(length(min = 1, max = 10))]
    pub name: String,
}

/// An edit of a customer.
#[validated_schema]
#[derive(Debug, Deserialize)]
pub struct EditCustomerRequest {
    /// The customer's nickname.
    pub nickname: Patch<String>,
    pub notes: Patch<String>,
    /// Where the customer is.
    pub place: Omittable<PlaceRequest>,
    /// Where the customer is billed; any place, the name blank included.
    #[validate(custom(function = any_place))]
    pub billed_at: Omittable<PlaceRequest>,
    /// The customer's code.
    #[pattern(r"^[A-Z]{3}$")]
    pub code: Option<String>,
    /// The customer's tags.
    #[validate(length(max = 2))]
    pub tags: Patch<Vec<String>>,
}

fn any_place(_: &Omittable<PlaceRequest>) -> Result<(), validator::ValidationError> {
    Ok(())
}

/// A page of customers.
#[validated_params]
#[derive(Debug, Deserialize)]
pub struct CustomerListParams {
    /// Which page, from zero.
    #[validate(range(min = 0))]
    pub page: i64,
    /// How many rows.
    pub page_size: PageSize<50>,
}

fn schema<T: PartialSchema>() -> Value {
    serde_json::to_value(T::schema()).unwrap()
}

#[test]
fn a_patch_is_published_as_an_optional_payload_its_meaning_said() {
    let schema = schema::<EditCustomerRequest>();
    let nickname = &schema["properties"]["nickname"];
    assert_eq!(nickname["type"], json!(["string", "null"]));
    assert_eq!(
        nickname["description"],
        "The customer's nickname.\n\nAbsent leaves the stored value as it is; `null` clears it; \
         a value replaces it."
    );
    assert_eq!(
        schema["properties"]["notes"]["description"],
        "Absent leaves the stored value as it is; `null` clears it; a value replaces it."
    );
}

#[test]
fn an_omittable_is_published_as_its_payload_never_null() {
    let schema = schema::<EditCustomerRequest>();
    assert_eq!(
        schema["properties"]["place"]["$ref"],
        "#/components/schemas/PlaceRequest"
    );
    assert_eq!(
        schema["properties"]["billed_at"]["$ref"],
        "#/components/schemas/PlaceRequest"
    );
    assert_eq!(schema["properties"]["code"]["pattern"], "^[A-Z]{3}$");
    assert!(schema.get("required").is_none(), "{schema}");
}

#[test]
fn a_patch_of_a_list_bounds_its_items_as_the_server_does() {
    let schema = schema::<EditCustomerRequest>();
    let tags = &schema["properties"]["tags"];
    assert_eq!(tags["type"], json!(["array", "null"]));
    assert_eq!(tags["maxItems"], 2);
    assert!(tags["items"].get("maxLength").is_none(), "{tags}");

    let edit: EditCustomerRequest =
        serde_json::from_value(json!({ "tags": ["a", "b", "c"] })).unwrap();
    let errors = edit.validate().unwrap_err();
    assert!(errors.field_errors().contains_key("tags"), "{errors}");
    let edit: EditCustomerRequest =
        serde_json::from_value(json!({ "tags": ["a long tag", "b"] })).unwrap();
    assert!(edit.validate().is_ok());
}

#[test]
fn every_wrapper_may_be_left_out() {
    let edit: EditCustomerRequest = serde_json::from_value(json!({})).unwrap();
    assert_eq!(edit.nickname, Patch::Ignore);
    assert_eq!(edit.place, Omittable(None));
    assert!(edit.validate().is_ok());

    let edit: EditCustomerRequest =
        serde_json::from_value(json!({ "nickname": null, "notes": "vip" })).unwrap();
    assert_eq!(edit.nickname, Patch::Null);
    assert_eq!(edit.notes, Patch::Value("vip".into()));

    assert!(serde_json::from_value::<EditCustomerRequest>(json!({ "place": null })).is_err());
}

#[test]
fn an_omittable_value_is_held_to_its_own_rules_unless_the_field_writes_its_own() {
    let edit: EditCustomerRequest =
        serde_json::from_value(json!({ "place": { "name": "" } })).unwrap();
    assert!(edit.validate().is_err());

    let edit: EditCustomerRequest =
        serde_json::from_value(json!({ "billed_at": { "name": "" } })).unwrap();
    assert!(edit.validate().is_ok());
}

#[test]
fn a_pattern_is_enforced_as_it_is_published() {
    let edit: EditCustomerRequest = serde_json::from_value(json!({ "code": "abc" })).unwrap();
    let errors = edit.validate().unwrap_err();
    assert!(errors.field_errors().contains_key("code"), "{errors}");
    let edit: EditCustomerRequest = serde_json::from_value(json!({ "code": "ABC" })).unwrap();
    assert!(edit.validate().is_ok());
}

#[test]
fn a_page_size_publishes_its_own_schema_inline_and_is_refused_outside_its_bounds() {
    let params = serde_json::to_value(CustomerListParams::into_params(|| None)).unwrap();
    let page_size = params
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "page_size")
        .unwrap();
    assert_eq!(page_size["in"], "query");
    assert_eq!(page_size["required"], false);
    assert_eq!(page_size["schema"]["type"], "integer");
    assert_eq!(page_size["schema"]["default"], 50);
    assert_eq!(page_size["schema"]["minimum"], 1);
    assert_eq!(page_size["schema"]["maximum"], 200);

    let listing: CustomerListParams = serde_json::from_value(json!({ "page": 0 })).unwrap();
    assert_eq!(listing.page_size, PageSize(50));
    assert!(listing.validate().is_ok());
    let listing: CustomerListParams =
        serde_json::from_value(json!({ "page": 0, "page_size": 0 })).unwrap();
    let errors = listing.validate().unwrap_err();
    assert!(errors.field_errors().contains_key("page_size"), "{errors}");
    let listing: CustomerListParams =
        serde_json::from_value(json!({ "page": 0, "page_size": 201 })).unwrap();
    let errors = listing.validate().unwrap_err();
    assert!(errors.field_errors().contains_key("page_size"), "{errors}");
}
