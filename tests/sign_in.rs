use app::models::User;
use laravel::model::create;
use laravel::sms;
use laravel::testing::prelude::*;

#[laravel::test]
async fn officers_sign_in_with_a_password_then_an_sms_code(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { phone: "+211920000111" }).await?;
    let sms = sms::fake();

    let first = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    first.assert_redirect_to("/login/code").assert_guest();

    let message = sms
        .queued()
        .into_iter()
        .find(|message| message.to() == "+211920000111")
        .unwrap();
    let code: String = message.text().chars().filter(char::is_ascii_digit).take(6).collect();
    app.post("/login/code")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    app.assert_database_has("audit_events", json!({ "entity_type": "user", "action": "signed_in" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_wrong_code_does_not_sign_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _sms = sms::fake();

    let first = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    app.post("/login/code")
        .with_cookies_from(&first)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_sends_no_code(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let sms = sms::fake();

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_invalid(&["email"]);

    sms.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_disabled_account_cannot_sign_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { disabled_at: laravel::now() }).await?;
    let sms = sms::fake();

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid(&["email"]);

    sms.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_disabled_account_is_signed_out_on_its_next_request(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { disabled_at: laravel::now() }).await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}
