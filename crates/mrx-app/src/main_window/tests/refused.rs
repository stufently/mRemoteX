//! A text that the properties have refused, together with everything else that can happen then.

use mrx_core::{NodeKind, SecretKind};

use super::*;

/// The input, the button "Own", a text that is refused and one that is not.
const FIELDS: [(&str, Option<&str>, &str, &str); 4] = [
    ("prop-name", None, " ", "web-02"),
    ("prop-host", None, "bad host", "127.0.0.2"),
    ("prop-port", Some("prop-port-own"), "70000", "2022"),
    ("prop-keepalive", Some("prop-keepalive-own"), "soon", "5"),
];

impl Fixture {
    /// Types it and leaves the field.
    pub fn type_and_leave(&self, input: &'static str, text: &str, cx: &mut TestAppContext) {
        self.replace_text(input, text, cx);
        self.press("enter", cx);
    }

    pub fn problems(&self, cx: &mut TestAppContext) -> usize {
        let texts = self.texts(cx);
        let all = [
            strings::NO_NAME,
            strings::BAD_HOST,
            strings::BAD_PORT,
            strings::BAD_KEEPALIVE,
        ];
        let is_shown = |problem: &&str| texts.lines().any(|line| line == *problem);
        all.iter().filter(|problem| is_shown(problem)).count()
    }

    fn host(&self, id: mrx_core::NodeId, cx: &mut TestAppContext) -> String {
        self.document(cx, |all| match &all.tree.get(id).unwrap().kind {
            NodeKind::Server { host, .. } => host.clone(),
            NodeKind::Folder | NodeKind::Foreign { .. } => panic!("not a server"),
        })
    }
}

#[gpui_kit::test]
async fn an_error_stays_until_its_own_field_is_right(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    for (first, (input, own, bad, good)) in FIELDS.into_iter().enumerate() {
        let name = format!("server-{first}");
        fixture.server(None, &name, cx);
        fixture.select(&name, cx);
        if let Some(own) = own {
            fixture.click(own, cx);
        }
        fixture.type_and_leave(input, bad, cx);
        assert_eq!(fixture.problems(cx), 1, "{input}");
        for (second, (other, own, bad, good)) in FIELDS.into_iter().enumerate() {
            if first == second {
                continue;
            }
            if let Some(own) = own {
                fixture.click(own, cx);
            }
            fixture.type_and_leave(other, bad, cx);
            assert_eq!(fixture.problems(cx), 2, "{input}, {other}");
            fixture.type_and_leave(other, good, cx);
            assert_eq!(fixture.problems(cx), 1, "{input}, {other}");
        }
        // A change without a text.
        fixture.click("prop-auth-password", cx);
        assert_eq!(fixture.problems(cx), 1, "{input}");
        assert_eq!(fixture.value_of(input, cx), bad);
        fixture.type_and_leave(input, good, cx);
        assert_eq!(fixture.problems(cx), 0, "{input}");
    }
}

#[gpui_kit::test]
async fn the_former_text_typed_again_is_no_error(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.server(None, "a", cx);
    fixture.select("a", cx);
    fixture.type_and_leave("prop-host", "bad host", cx);
    fixture.type_and_leave("prop-host", "a.example", cx);
    assert_eq!(fixture.problems(cx), 0);
}

/// It would go to the former server.
#[gpui_kit::test]
async fn no_password_is_saved_next_to_a_refused_address(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    for (name, (input, own, bad, good)) in ["a", "b"].into_iter().zip([FIELDS[1], FIELDS[2]]) {
        let id = fixture.server(None, name, cx);
        fixture.select(name, cx);
        if let Some(own) = own {
            fixture.click(own, cx);
        }
        fixture.type_and_leave(input, bad, cx);
        let before = fixture.notices(cx);
        let type_password = |cx: &mut TestAppContext| {
            fixture.click("prop-password-saved", cx);
            fixture.type_into("prop-password", "hunter2", cx);
            fixture.press("enter", cx);
            assert_eq!(fixture.typed_secrets(cx), 0);
            fixture.saved_secret(id, SecretKind::Password, cx)
        };
        assert_eq!(type_password(cx), None, "{input}");
        assert_eq!(fixture.problems(cx), 1, "{input}");
        assert_eq!(fixture.notices(cx), before + 1, "{input}");
        fixture.type_and_leave(input, good, cx);
        assert_eq!(type_password(cx).as_deref(), Some("hunter2"), "{input}");
    }
}

/// The window that closes writes the address first.
#[gpui_kit::test]
async fn closing_saves_no_password_for_the_former_address(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "a", cx);
    fixture.select("a", cx);
    fixture.type_and_leave("prop-host", "bad host", cx);
    fixture.click("prop-password-saved", cx);
    fixture.type_into("prop-password", "hunter2", cx);
    assert!(!fixture.close(cx) && !fixture.is_gone(cx));
    assert_eq!(fixture.saved_secret(id, SecretKind::Password, cx), None);
    assert_eq!(fixture.problems(cx), 1);
}

/// What was refused goes, and the user hears of it. The rest is kept.
#[gpui_kit::test]
async fn another_row_tells_what_was_not_changed(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let [a, _] = ["a", "b"].map(|name| fixture.server(None, name, cx));
    fixture.select("a", cx);
    fixture.type_and_leave("prop-host", "bad host", cx);
    fixture.click("prop-user-own", cx);
    fixture.window(cx, |window, cx| window.input("admin", cx));
    fixture.select("b", cx);
    assert_eq!(fixture.host(a, cx), "a.example");
    assert_eq!(fixture.own(a, cx).user.as_deref(), Some("admin"));
    assert_eq!(fixture.notices(cx), 1);

    fixture.type_and_leave("prop-host", "bad host", cx);
    fixture.click("prop-password-saved", cx);
    fixture.type_into("prop-password", "hunter2", cx);
    fixture.select("a", cx);
    let b = fixture.document(cx, |all| all.tree.find("b")[0]);
    assert_eq!(fixture.saved_secret(b, SecretKind::Password, cx), None);
    assert_eq!(fixture.typed_secrets(cx), 0);
}
