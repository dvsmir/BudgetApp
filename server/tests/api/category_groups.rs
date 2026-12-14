use serde_json::{Value, json};

use crate::support::{App, find, id};

async fn group(app: &App, name: &str) -> i64 {
    id(&app.post("/category-groups", json!({ "name": name })).await)
}

/// Changes the current version of a category or group.
async fn change(app: &App, list: &str, record: i64, body: Value) -> Value {
    let version = find(&app.get(list).await, record)["version"].clone();
    let path = format!("{list}/{record}?version={version}");
    app.ok("PATCH", &path, body).await
}

/// Names of the expense categories in the listed order, with the group where it changes.
async fn shown(app: &App) -> String {
    let groups = app.get("/category-groups").await;
    let mut parts = vec![];
    let mut last = json!(-1);
    for category in app.get("/categories").await.as_array().unwrap() {
        if category["type"] == "income" {
            continue;
        }
        if category["groupId"] != last {
            last = category["groupId"].clone();
            parts.push(match last.as_i64() {
                Some(group) => format!("{}:", find(&groups, group)["name"].as_str().unwrap()),
                None => "-:".into(),
            });
        }
        parts.push(category["name"].as_str().unwrap().into());
    }
    parts.join(" ")
}

#[tokio::test]
async fn categories_are_listed_in_groups_and_order() {
    let app = App::new().await;
    let [food, fun, home, repairs] = [
        app.category("expense", "Groceries").await,
        app.category("expense", "Fun").await,
        app.category("expense", "Household").await,
        app.category("expense", "Repairs").await,
    ];
    app.category("income", "Salary").await;
    // New ones go to the end, whatever their name is.
    assert_eq!(shown(&app).await, "-: Groceries Fun Household Repairs");

    let living = group(&app, "Home").await;
    let daily = group(&app, "Daily").await;
    for category in [home, repairs] {
        change(&app, "/categories", category, json!({ "groupId": living })).await;
    }
    change(&app, "/categories", food, json!({ "groupId": daily })).await;
    assert_eq!(
        shown(&app).await,
        "Home: Household Repairs Daily: Groceries -: Fun"
    );

    // A category moves in its group, and into another one at a chosen place.
    change(&app, "/categories", repairs, json!({ "position": 0 })).await;
    let body = json!({ "groupId": living, "position": 1 });
    change(&app, "/categories", fun, body).await;
    assert_eq!(
        shown(&app).await,
        "Home: Repairs Fun Household Daily: Groceries"
    );
    change(&app, "/category-groups", daily, json!({ "position": 0 })).await;
    change(&app, "/categories", repairs, json!({ "position": 99 })).await;
    assert_eq!(
        shown(&app).await,
        "Daily: Groceries Home: Fun Household Repairs"
    );

    // A new category can start in a group, and another change keeps it there.
    let body = json!({ "type": "expense", "name": "Garden", "groupId": living });
    let garden = id(&app.post("/categories", body).await);
    change(&app, "/categories", garden, json!({ "name": "Balcony" })).await;
    change(&app, "/categories", fun, json!({ "groupId": null })).await;
    assert_eq!(
        shown(&app).await,
        "Daily: Groceries Home: Household Repairs Balcony -: Fun"
    );
}

#[tokio::test]
async fn deleting_a_group_keeps_its_categories() {
    let app = App::new().await;
    let home = group(&app, "Home").await;
    for name in ["Household", "Repairs"] {
        let body = json!({ "type": "expense", "name": name, "groupId": home });
        app.post("/categories", body).await;
    }
    app.category("expense", "Fun").await;
    let path = format!("/category-groups/{home}?version=1");
    app.ok("DELETE", &path, Value::Null).await;
    assert_eq!(shown(&app).await, "-: Fun Household Repairs");
    assert_eq!(app.get("/category-groups").await, json!([]));
}

#[tokio::test]
async fn group_names_are_unique_and_changes_need_the_current_version() {
    let app = App::new().await;
    let home = group(&app, "Home").await;
    let food = group(&app, "Еда").await;
    let taken = (409, "name_taken".to_owned(), "name".to_owned());
    let body = json!({ "name": "hOME" });
    assert_eq!(app.refused("POST", "/category-groups", body).await, taken);
    let path = format!("/category-groups/{home}?version=1");
    let body = json!({ "name": "ЕДА" });
    assert_eq!(app.refused("PATCH", &path, body).await, taken);

    app.ok("PATCH", &path, json!({ "name": "House" })).await;
    for (method, body) in [
        ("PATCH", json!({ "name": "Flat" })),
        ("DELETE", Value::Null),
    ] {
        let refused = app.refused(method, &path, body).await;
        assert_eq!(refused.1, "version_conflict");
    }
    let names: Vec<Value> = app
        .get("/category-groups")
        .await
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        names[0],
        json!({ "id": home, "name": "House", "version": 2 })
    );
    // Its place did not change, and neither did the other group.
    assert_eq!(names[1], json!({ "id": food, "name": "Еда", "version": 1 }));

    let refused = app
        .refused("DELETE", "/category-groups/99?version=1", Value::Null)
        .await;
    assert_eq!(refused.0, 404);
}

#[tokio::test]
async fn income_categories_have_no_group_or_order() {
    let app = App::new().await;
    let home = group(&app, "Home").await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    let path = format!("/categories/{salary}?version=1");
    for (body, field) in [
        (json!({ "groupId": home }), "groupId"),
        (json!({ "position": 0 }), "position"),
    ] {
        let refused = app.refused("PATCH", &path, body).await;
        assert_eq!(refused, (422, "invalid".into(), field.into()));
    }
    let body = json!({ "type": "income", "name": "Rent", "groupId": home });
    assert_eq!(app.refused("POST", "/categories", body).await.2, "groupId");
    let path = format!("/categories/{food}?version=1");
    let refused = app.refused("PATCH", &path, json!({ "groupId": 99 })).await;
    assert_eq!(refused.2, "groupId");
    // Nothing of the refused requests was saved.
    assert_eq!(app.get("/categories").await.as_array().unwrap().len(), 2);
}
