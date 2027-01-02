//! Which app opens what. Picking an app in the open list saves it at once.
use super::{ControlCenter, section};
use bd_desktop::file_associations::{self, App, Choice, KINDS, Kind};
use bd_gui::{Icon, Role, col, color, icon_view, list_row, note, row};
use bd_gui::{
    prelude::*,
    ui::{Context, Div, div, px},
};

#[derive(Default)]
pub struct DefaultApps {
    /// Unread until the page is first shown.
    choices: Vec<Choice>,
    open: Option<usize>,
    busy: bool,
}
fn icon(kind: &Kind) -> Icon {
    match kind.name {
        "Web links" => Icon::Network,
        "Folders" => Icon::Files,
        "Email" => Icon::Send,
        "Torrents" => Icon::Download,
        "Images" => Icon::Image,
        "Video" => Icon::Play,
        "Terminal" => Icon::Apps,
        _ => Icon::Document,
    }
}
/// Synthetic choices for pictures and tests.
fn fixture() -> Vec<Choice> {
    let app = |name: &str| App {
        id: format!("{name}.desktop"),
        name: name.into(),
    };
    KINDS
        .into_iter()
        .map(|kind| Choice {
            kind,
            current: (kind.name != "Email").then(|| app("Sample")),
            apps: match kind.name {
                "Email" => vec![],
                _ => vec![app("Another"), app("Sample")],
            },
        })
        .collect()
}
impl ControlCenter {
    pub fn refresh_defaults(&mut self, cx: &mut Context<Self>) {
        if self.fixture {
            self.defaults.choices = fixture();
            self.defaults.open = Some(0);
        } else if !self.defaults.busy {
            self.read_defaults(None, cx);
        }
    }
    /// Save a choice if there is one, then show what the system says now.
    fn read_defaults(&mut self, chosen: Option<(Kind, App)>, cx: &mut Context<Self>) {
        self.defaults.busy = true;
        cx.spawn(async move |weak, cx| {
            let (status, choices) =
                cx.background_executor()
                    .spawn(async move {
                        let status = chosen.map(|(kind, app)| {
                            match file_associations::choose(&kind, &app.id) {
                                Ok(()) => format!("{}: now {}.", kind.name, app.name),
                                Err(error) => format!("{}: {error}.", kind.name),
                            }
                        });
                        (status, file_associations::load())
                    })
                    .await;
            let _ = weak.update(cx, |view, cx| {
                view.defaults.busy = false;
                view.defaults.choices = choices;
                if let Some(status) = status {
                    view.status = status;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn choose_default(&mut self, kind: Kind, app: App, cx: &mut Context<Self>) {
        if self.fixture || self.defaults.busy {
            return;
        }
        self.defaults.open = None;
        self.read_defaults(Some((kind, app)), cx);
    }
    pub fn default_apps_page(&self, cx: &mut Context<Self>) -> Div {
        let mut list = section(Icon::Apps, "Open with");
        if self.defaults.choices.is_empty() {
            list = list.child(note("Looking at installed apps…"));
        }
        for (index, choice) in self.defaults.choices.iter().enumerate() {
            let open = self.defaults.open == Some(index);
            let name = match &choice.current {
                Some(app) => app.name.clone(),
                None if choice.apps.is_empty() => "No app installed".into(),
                None => "Not chosen".into(),
            };
            list = list.child(
                list_row(("default", index), open)
                    .aria_label(format!("{}: {name}", choice.kind.name))
                    .aria_expanded(open)
                    .py_2()
                    .child(
                        row()
                            .gap_2()
                            .child(icon_view(icon(&choice.kind), 18., Role::Muted))
                            .child(div().w(px(110.)).flex_none().child(choice.kind.name))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_color(color(Role::Muted))
                                    .child(name),
                            ),
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.defaults.open = (!open).then_some(index);
                        cx.notify();
                    })),
            );
            if open {
                list = list.child(self.default_options(index, choice, cx));
            }
        }
        col().gap_3().child(list).child(note(
            "Every desktop on this computer shares these, except that Plasma keeps its own terminal.",
        ))
    }
    fn default_options(&self, index: usize, choice: &Choice, cx: &mut Context<Self>) -> Div {
        let mut options = col().gap_0().pl(px(26.));
        if choice.apps.is_empty() {
            options = options.child(note("Install an app that can open this, then refresh."));
        }
        for (number, app) in choice.apps.iter().enumerate() {
            let chosen = choice.current.as_ref().is_some_and(|now| now.id == app.id);
            let (kind, picked) = (choice.kind, app.clone());
            options = options.child(
                list_row(("default-app", index * 1000 + number), false)
                    .aria_label(app.name.clone())
                    .aria_selected(chosen)
                    .child(
                        row()
                            .child(div().flex_1().truncate().child(app.name.clone()))
                            .when(chosen, |d| {
                                d.child(icon_view(Icon::Check, 18., Role::Accent))
                            }),
                    )
                    .when(!chosen, |d| {
                        d.on_click(cx.listener(move |view, _, _, cx| {
                            view.choose_default(kind, picked.clone(), cx)
                        }))
                    }),
            );
        }
        options
    }
}
