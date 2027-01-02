//! M8: a suspension or a change of role applies at once, and nobody can change anything while
//! their account cannot be checked.
#![allow(clippy::result_large_err)]

mod core_stand_in;

use core_stand_in::{admin, ask, customer, guest, reply, Core};
use graphql::query_handler::admin_roles::{
    resolve_account_status_by_user_id, resolve_admin_from_db, ACCOUNT_STATUS_UNKNOWN,
};
use proto::proto::core::{UserResponse, UserRoleResponse, UserRolesResponse, UsersResponse};
use proto::tonic::Status;
use std::sync::{mpsc, Arc, Mutex};

/// What core has saved about one customer.
#[derive(Clone)]
struct Saved {
    status: &'static str,
    role: &'static str,
}

fn user(saved: &Saved) -> UsersResponse {
    UsersResponse {
        items: vec![UserResponse {
            user_id: 7,
            role_id: Some(2),
            user_status: Some(saved.status.into()),
            ..Default::default()
        }],
    }
}

async fn core_with(saved: &Arc<Mutex<Saved>>) -> Core {
    let saved = saved.clone();
    Core::start(move |method, _| {
        let mut saved = saved.lock().unwrap();
        match method {
            "SetUserStatus" => saved.status = "suspended",
            "UpdateUser" | "UpdateUserRole" => saved.role = "customer",
            "SearchUserRole" => {
                return reply(UserRolesResponse {
                    items: vec![UserRoleResponse {
                        role_id: 2,
                        role_name: saved.role.into(),
                    }],
                })
            }
            _ => {}
        }
        if method == "UpdateUserRole" {
            return reply(UserRolesResponse::default());
        }
        reply(user(&saved))
    })
    .await
}

fn saved(status: &'static str, role: &'static str) -> Arc<Mutex<Saved>> {
    Arc::new(Mutex::new(Saved { status, role }))
}

const SUSPEND: &str =
    r#"mutation { setUserStatus(input: { userId: "7", status: "suspended" }) { userId } }"#;

#[tokio::test]
async fn m8_a_suspension_applies_to_the_next_request() {
    let core = core_with(&saved("active", "admin")).await;
    for _ in 0..2 {
        let before = resolve_admin_from_db("m8-suspended", None).await.unwrap();
        assert_eq!(before.account_status.as_deref(), Some("active"));
    }
    assert_eq!(core.calls("SearchUser").len(), 1, "remembered for a while");

    ask(admin(), SUSPEND).await;
    let after = resolve_admin_from_db("m8-suspended", None).await.unwrap();
    assert_eq!(after.account_status.as_deref(), Some("suspended"));
}

#[tokio::test]
async fn m8_losing_the_admin_role_applies_to_the_next_request() {
    for (sub, change) in [
        (
            "m8-user",
            r#"mutation { updateUser(input: { userId: "7", roleId: "3" }) { userId } }"#,
        ),
        (
            "m8-role",
            r#"mutation { updateUserRole(input: { roleId: "2", roleName: "customer" }) { roleId } }"#,
        ),
    ] {
        let _core = core_with(&saved("active", "admin")).await;
        assert!(resolve_admin_from_db(sub, None).await.unwrap().is_admin);
        let answer = ask(admin(), change).await;
        assert!(answer["errors"].is_null(), "{answer}");
        let after = resolve_admin_from_db(sub, None).await.unwrap();
        assert!(!after.is_admin, "{change}");
    }
}

/// The lookup reads the old status, and finishes only after the suspension.
#[tokio::test(flavor = "multi_thread")]
async fn m8_a_lookup_that_was_already_running_is_not_remembered() {
    let (reached, has_reached) = mpsc::channel();
    let (go_on, may_go_on) = mpsc::channel::<()>();
    let waiting = Mutex::new(Some((reached, may_go_on)));
    let state = saved("active", "customer");
    let core_state = state.clone();
    let _core = Core::start(move |method, _| {
        let old = core_state.lock().unwrap().clone();
        if method == "SearchUserRole" {
            return reply(UserRolesResponse::default());
        }
        if method == "SetUserStatus" {
            core_state.lock().unwrap().status = "suspended";
        } else if let Some((reached, may_go_on)) = waiting.lock().unwrap().take() {
            reached.send(()).unwrap();
            may_go_on.recv().unwrap();
        }
        reply(user(&old))
    })
    .await;
    let slow = tokio::spawn(resolve_admin_from_db("m8-slow", None));
    tokio::task::spawn_blocking(move || has_reached.recv().unwrap())
        .await
        .unwrap();
    ask(admin(), SUSPEND).await;
    go_on.send(()).unwrap();
    slow.await.unwrap().unwrap();
    let after = resolve_admin_from_db("m8-slow", None).await.unwrap();
    assert_eq!(after.account_status.as_deref(), Some("suspended"));
}

#[tokio::test]
async fn m8_nothing_can_be_changed_while_the_account_cannot_be_checked() {
    let core = Core::start(|_, _| Err(Status::unavailable("core is busy"))).await;
    let status = resolve_account_status_by_user_id(7, None).await;
    assert_eq!(status.as_deref(), Some(ACCOUNT_STATUS_UNKNOWN));
    let asked = core.total_calls();

    let change = r#"mutation { updateUser(input: { userId: "7", firstName: "A" }) { userId } }"#;
    for mut caller in [customer("7"), admin()] {
        caller.account_status = status.clone();
        let answer = ask(caller, change).await;
        let message = answer["errors"][0]["message"].as_str().unwrap();
        assert!(message.contains("try again"), "{message}");
    }
    assert_eq!(core.total_calls(), asked, "nothing reached core");

    // Looking around still works, and so does everything for visitors.
    for mut caller in [customer("7"), guest()] {
        if caller.jwt_user_id().is_some() {
            caller.account_status = status.clone();
        }
        let answer = ask(caller, "{ __typename }").await;
        assert!(answer["errors"].is_null(), "{answer}");
    }
}
