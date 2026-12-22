//! A few request types through the attributes, and both halves of the
//! bridge: what `Validate::validate()` refuses, and what the OpenAPI
//! document publishes.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, OpenApi};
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

    #[pattern(r"^[A-Z]{3}$")]
    pub code: Option<String>,
}

#[validated_params]
#[into_params(parameter_in = Path)]
#[derive(Deserialize)]
#[allow(dead_code)]
struct UserPath {
    #[validate(range(min = 1))]
    pub id: i64,
}

#[validated_schema]
#[derive(Deserialize)]
struct Phone {
    #[pattern(r"^\+[1-9][0-9]{7,14}$")]
    pub number: String,

    #[pattern(r"^[0-9]{1,6}$")]
    #[validate(length(max = 6))]
    pub extension: Option<String>,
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
        code: None,
    };
    assert!(p.validate().is_err());
}

#[test]
fn params_validate_happy_path() {
    let p = ListParams {
        page: 0,
        page_size: 20,
        search: Some("query".into()),
        code: Some("ABC".into()),
    };
    assert!(p.validate().is_ok());
}

#[test]
fn a_pattern_is_enforced() {
    let phone = |number: &str, extension: Option<&str>| Phone {
        number: number.into(),
        extension: extension.map(Into::into),
    };
    assert!(phone("+525512345678", None).validate().is_ok());
    assert!(phone("+525512345678", Some("123")).validate().is_ok());
    let errs = phone("5512345678", None).validate().unwrap_err();
    assert!(errs.field_errors().contains_key("number"));
    let errs = phone("+525512345678", Some("12a")).validate().unwrap_err();
    assert!(errs.field_errors().contains_key("extension"));
    let params = ListParams {
        page: 0,
        page_size: 20,
        search: None,
        code: Some("abc".into()),
    };
    assert!(params
        .validate()
        .unwrap_err()
        .field_errors()
        .contains_key("code"));
}

// ── OpenAPI schema side ──────────────────────────────────────────────

#[derive(OpenApi)]
#[openapi(components(schemas(CreateUser, Tag, Phone)))]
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

#[test]
fn openapi_carries_the_pattern_enforced() {
    let json = serde_json::to_value(ApiDoc::openapi()).unwrap();
    let phone = &json["components"]["schemas"]["Phone"]["properties"];
    assert_eq!(phone["number"]["pattern"], r"^\+[1-9][0-9]{7,14}$");
    assert_eq!(phone["extension"]["pattern"], "^[0-9]{1,6}$");
    assert_eq!(phone["extension"]["maxLength"], 6);
}

fn params<P: IntoParams>() -> Vec<serde_json::Value> {
    P::into_params(|| None)
        .into_iter()
        .map(|p| serde_json::to_value(p).unwrap())
        .collect()
}

#[test]
fn params_are_read_from_the_query_unless_they_say_otherwise() {
    let list = params::<ListParams>();
    assert!(list.iter().all(|p| p["in"] == "query"), "{list:?}");
    let page_size = list.iter().find(|p| p["name"] == "page_size").unwrap();
    assert_eq!(page_size["schema"]["minimum"], 1);
    assert_eq!(page_size["schema"]["maximum"], 200);
    let code = list.iter().find(|p| p["name"] == "code").unwrap();
    assert_eq!(code["schema"]["pattern"], "^[A-Z]{3}$");
    assert_eq!(code["required"], false);

    let path = params::<UserPath>();
    assert_eq!(path[0]["in"], "path");
    assert_eq!(path[0]["schema"]["minimum"], 1);
}

/// The README's expansion example, and the JSON it says utoipa publishes.
#[test]
fn the_readme_s_example_publishes_what_the_readme_says() {
    use utoipa::PartialSchema;

    #[validated_schema]
    #[derive(Deserialize)]
    #[allow(dead_code)]
    pub struct CreateUserRequest {
        #[validate(length(min = 1, max = 100))]
        pub name: String,

        #[validate(email, length(max = 254))]
        pub email: Option<String>,

        #[pattern(r"^[a-z]{2}$")]
        pub language: String,
    }

    assert_eq!(
        serde_json::to_value(CreateUserRequest::schema()).unwrap(),
        serde_json::json!({
          "type": "object",
          "required": ["name", "language"],
          "properties": {
            "name": { "type": "string", "minLength": 1, "maxLength": 100 },
            "email": { "type": ["string", "null"], "format": "email", "maxLength": 254 },
            "language": { "type": "string", "pattern": "^[a-z]{2}$" }
          }
        })
    );
}
