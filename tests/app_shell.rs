mod support;

use laravel::testing::prelude::*;
use support::officer;

#[laravel::test]
async fn pages_default_to_english_left_to_right(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_inertia()
        .component("Auth/Login")
        .equals("locale.lang", "en")
        .equals("locale.dir", "ltr")
        .equals("t.login.title", "Sign in to SLIMS");

    Ok(())
}

#[laravel::test]
async fn anyone_can_switch_to_arabic_before_signing_in(app: Application) -> laravel::Result<()> {
    let switched = app
        .post("/locale")
        .header("referer", "/login")
        .form([("locale", "ar")])
        .await;
    switched.assert_redirect();

    app.get("/login")
        .with_cookies_from(&switched)
        .await
        .assert_inertia()
        .equals("locale.lang", "ar")
        .equals("locale.dir", "rtl")
        .equals("t.login.title", "تسجيل الدخول إلى SLIMS");
    app.get("/login")
        .with_cookies_from(&switched)
        .await
        .assert_see("dir=\"rtl\"");

    Ok(())
}

#[laravel::test]
async fn an_unknown_language_is_refused(app: Application) -> laravel::Result<()> {
    app.post("/locale")
        .header("referer", "/login")
        .form([("locale", "fr")])
        .await
        .assert_invalid(&["locale"]);

    app.get("/login").await.assert_inertia().equals("locale.lang", "en");

    Ok(())
}

#[laravel::test]
async fn the_language_follows_the_officer_through_the_app(app: Application) -> laravel::Result<()> {
    let clerk = officer("PLC", None).await?;
    let switched = app
        .post("/locale")
        .acting_as(&clerk)
        .header("referer", "/dashboard")
        .form([("locale", "ar")])
        .await;
    switched.assert_redirect();

    app.get("/dashboard")
        .acting_as(&clerk)
        .with_cookies_from(&switched)
        .await
        .assert_inertia()
        .equals("locale.dir", "rtl")
        .equals("t.nav.sign_out", "تسجيل الخروج");

    Ok(())
}

#[test]
fn every_arabic_string_has_an_english_original() {
    let english: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("../resources/lang/en.json")).unwrap();
    let arabic: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("../resources/lang/ar.json")).unwrap();

    let keys = |dictionary: &serde_json::Map<String, serde_json::Value>| -> Vec<String> {
        dictionary
            .iter()
            .flat_map(|(group, strings)| {
                strings
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(move |key| format!("{group}.{key}"))
            })
            .collect()
    };
    let (english, arabic) = (keys(&english), keys(&arabic));
    let missing: Vec<_> = english.iter().filter(|key| !arabic.contains(key)).collect();
    let stray: Vec<_> = arabic.iter().filter(|key| !english.contains(key)).collect();
    assert!(missing.is_empty(), "untranslated: {missing:?}");
    assert!(stray.is_empty(), "not in English: {stray:?}");
}

#[laravel::test]
async fn administrators_are_offered_the_administration_pages(app: Application) -> laravel::Result<()> {
    let admin = officer("ADM", None).await?;

    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("can.administer", true)
        .equals("can.handleEvidence", false)
        .equals("can.requestLocks", false);

    Ok(())
}

#[laravel::test]
async fn officers_are_not_offered_or_shown_the_administration_pages(app: Application) -> laravel::Result<()> {
    let surveyor = officer("SUR", None).await?;

    app.get("/dashboard")
        .acting_as(&surveyor)
        .await
        .assert_inertia()
        .equals("can.administer", false)
        .equals("can.handleEvidence", true)
        .equals("can.requestLocks", false);

    for page in ["/users", "/devices", "/sync", "/parcel-locks"] {
        app.get(page).acting_as(&surveyor).await.assert_forbidden();
    }

    Ok(())
}
