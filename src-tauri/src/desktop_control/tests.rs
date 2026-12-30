use super::*;
use crate::actions::permission::{evaluate_permission_decision, PermissionDecision};
use crate::actions::registry::{ActionPermissionLevel, ActionRiskTag};
use crate::actions::tool_settings::ToolSettings;
use serde_json::json;

fn action(source: ActionSource, server: Option<&str>, name: &str) -> ActionInfo {
    ActionInfo {
        id: format!("mcp__{name}"),
        name: name.to_string(),
        source,
        server_name: server.map(str::to_string),
        description: String::new(),
        parameters: vec![],
        needs_feedback: true,
        risk_tags: vec![ActionRiskTag::Read, ActionRiskTag::Write],
        permission_level: ActionPermissionLevel::Elevated,
    }
}

fn mcp(server: &str, name: &str) -> ActionInfo {
    action(ActionSource::Mcp, Some(server), name)
}

#[test]
fn changing_tools_need_a_click_and_looking_tools_do_not() {
    for name in [
        "desktop_click",
        "desktop_type",
        "desktop_launch",
        "desktop_brand_new",
    ] {
        assert!(requires_confirmation(&mcp("agent-desktop", name)), "{name}");
    }
    for name in [
        "desktop_snapshot",
        "desktop_list-windows",
        "desktop_list_apps",
    ] {
        assert!(
            !requires_confirmation(&mcp("agent-desktop", name)),
            "{name}"
        );
    }
    // A renamed server keeps the tool prefix; the preset name covers unprefixed tools.
    assert!(requires_confirmation(&mcp("my-hands", "desktop_press")));
    assert!(requires_confirmation(&mcp("agent-desktop", "click")));
    assert!(!requires_confirmation(&mcp("filesystem", "write_file")));
    assert!(!requires_confirmation(&action(
        ActionSource::Builtin,
        None,
        "desktop_click"
    )));
}

#[test]
fn the_permission_policy_holds_a_changing_tool_at_default_settings() {
    let settings = ToolSettings {
        max_tool_rounds: 10,
        enabled_tools: Default::default(),
        max_permission_level: ActionPermissionLevel::Elevated,
        blocked_risk_tags: vec![],
    };
    assert!(matches!(
        evaluate_permission_decision(&mcp("agent-desktop", "desktop_click"), &settings),
        PermissionDecision::DenyPendingApproval { .. }
    ));
    assert_eq!(
        evaluate_permission_decision(&mcp("agent-desktop", "desktop_snapshot"), &settings),
        PermissionDecision::Allow
    );
}

#[test]
fn a_card_lives_exactly_as_long_as_the_wait() {
    let args = HashMap::from([
        ("text".to_string(), "x".repeat(900)),
        ("ref".to_string(), "@e5".to_string()),
    ]);
    let id = "card-lifetime-test";
    let requested = json!({"approval_status": "requested", "approval_request_id": id});
    assert!(hold(Some(&mcp("filesystem", "write_file")), &args, id).is_none());
    assert!(!announces_card(&requested));

    let card = hold(Some(&mcp("agent-desktop", "desktop_type")), &args, id);
    assert!(announces_card(&requested));
    assert!(!announces_card(
        &json!({"approval_status": "approved", "approval_request_id": id})
    ));
    let listed = waiting()
        .into_iter()
        .find(|entry| entry.approval_request_id == id)
        .unwrap();
    assert_eq!(listed.tool, "desktop_type");
    assert!(listed.arguments.starts_with("ref: @e5\ntext: xxx"));
    assert_eq!(listed.arguments.chars().count(), MAX_ARGUMENT_CHARS + 1);

    drop(card);
    assert!(!announces_card(&requested));
}
