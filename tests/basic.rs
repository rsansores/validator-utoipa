//! Integration tests: compile a few DTOs through the macro, then exercise
//! both halves of the bridge — runtime `Validate::validate()` and the
//! `utoipa::ToSchema` -> JSON schema path.

use serde::{Deserialize, Serialize};
use utoipa::OpenApi;
use validator::Validate;
use validator_utoipa::{validated_params, validated_schema};

#[validated_schema]
#[derive(Deserialize)]
struct CreateUser {
    #[validate(length(min = 1, max = 100))]
    pub name: String,

    #[validate(email, length(max = 254))]
    pub email: String,

    #[validate(length(max = 2000))]
    pub bio: Option<String>,

    #[validate(range(min = 0, max = 130))]
    pub age: Option<i32>,

    #[validate(length(min = 1, max = 50), nested)]
    pub tags: Vec<Tag>,
}

// `Serialize` is required because validator's `length` rule passes the
// value to `ValidationError::add_param` in the error path, and the outer
// `length(..., nested)` on `Vec<Tag>` makes Tag participate in that.
#[validated_schema]
#[derive(Serialize, Deserialize)]
struct Tag {
    #[validate(length(min = 1, max = 50))]
    pub label: String,
}

#[validated_params]
#[derive(Deserialize)]
struct ListParams {
    #[validate(range(min = 0))]
    pub page: i64,

    #[validate(range(min = 1, max = 200))]
    pub page_size: i64,

    #[validate(length(max = 200))]
    pub search: Option<String>,
}

// ── Runtime validate side ────────────────────────────────────────────

#[test]
fn validate_rejects_empty_name() {
    let r = CreateUser {
        name: String::new(),
        email: "a@b.com".into(),
        bio: None,
        age: None,
        tags: vec![],
    };
    let errs = r.validate().unwrap_err();
    assert!(errs.field_errors().contains_key("name"));
}

#[test]
fn validate_rejects_bad_email() {
    let r = CreateUser {
        name: "x".into(),
        email: "not-an-email".into(),
        bio: None,
        age: None,
        tags: vec![],
    };
    assert!(r.validate().is_err());
}

#[test]
fn validate_rejects_age_out_of_range() {
    let r = CreateUser {
        name: "x".into(),
        email: "a@b.com".into(),
        bio: None,
        age: Some(200),
        tags: vec![],
    };
    let errs = r.validate().unwrap_err();
    assert!(errs.field_errors().contains_key("age"));
}

#[test]
fn validate_happy_path() {
    let r = CreateUser {
        name: "Ada".into(),
        email: "ada@example.com".into(),
        bio: Some("hi".into()),
        age: Some(30),
        tags: vec![Tag {
            label: "rust".into(),
        }],
    };
    assert!(r.validate().is_ok());
}

#[test]
fn params_validate_rejects_huge_page_size() {
    let p = ListParams {
        page: 0,
        page_size: 9_999,
        search: None,
    };
    assert!(p.validate().is_err());
}

#[test]
fn params_validate_happy_path() {
    let p = ListParams {
        page: 0,
        page_size: 20,
        search: Some("query".into()),
    };
    assert!(p.validate().is_ok());
}

// ── OpenAPI schema side ──────────────────────────────────────────────

#[derive(OpenApi)]
#[openapi(components(schemas(CreateUser, Tag)))]
struct ApiDoc;

#[test]
fn openapi_carries_length_constraints() {
    let spec = ApiDoc::openapi();
    let json = serde_json::to_value(&spec).unwrap();
    let schema = &json["components"]["schemas"]["CreateUser"];
    let name = &schema["properties"]["name"];
    assert_eq!(name["type"], "string");
    assert_eq!(name["minLength"], 1);
    assert_eq!(name["maxLength"], 100);
}

#[test]
fn openapi_carries_range_constraints() {
    let spec = ApiDoc::openapi();
    let json = serde_json::to_value(&spec).unwrap();
    let age = &json["components"]["schemas"]["CreateUser"]["properties"]["age"];
    assert_eq!(age["minimum"], 0);
    assert_eq!(age["maximum"], 130);
}

#[test]
fn openapi_carries_email_format() {
    let spec = ApiDoc::openapi();
    let json = serde_json::to_value(&spec).unwrap();
    let email = &json["components"]["schemas"]["CreateUser"]["properties"]["email"];
    assert_eq!(email["format"], "email");
    assert_eq!(email["maxLength"], 254);
}

#[test]
fn openapi_marks_option_as_not_required() {
    let spec = ApiDoc::openapi();
    let json = serde_json::to_value(&spec).unwrap();
    let required = json["components"]["schemas"]["CreateUser"]["required"]
        .as_array()
        .unwrap();
    let required: Vec<&str> = required.iter().map(|v| v.as_str().unwrap()).collect();
    assert!(required.contains(&"name"));
    assert!(required.contains(&"email"));
    assert!(!required.contains(&"bio"));
    assert!(!required.contains(&"age"));
}

#[test]
fn openapi_vec_uses_min_items_max_items() {
    let spec = ApiDoc::openapi();
    let json = serde_json::to_value(&spec).unwrap();
    let tags = &json["components"]["schemas"]["CreateUser"]["properties"]["tags"];
    assert_eq!(tags["minItems"], 1);
    assert_eq!(tags["maxItems"], 50);
}
