//! A question of Pec with its answers. The director picks one, plays it when it is in the game, and
//! then uses it.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div, px,
};
use jg_protocol::jg_domain::common::DecisionId;
use jg_protocol::jg_domain::decision::Decision;

use super::director::Submit;
use super::kit::{Ink, InkButton, pick_card, pick_line, say};
use super::notes::{NotesView, spoken};
use crate::theme::Look;
use crate::{ids, words};

/// `picked` is the label of an answer.
pub fn question(
    decision: &Decision,
    picked: Option<&str>,
    decide: Option<Submit<(DecisionId, String)>>,
    look: &Look,
    cx: &Context<NotesView>,
) -> Div {
    let id = decision.id;
    let mut text = format!("**{}**\n\n{}", decision.title, context(&decision.body));
    if decision.is_tried() {
        text = format!("{}\n\n{}", text.trim_end(), words::PICK_AND_PLAY);
    }
    let answers = decision.options.iter().enumerate().map(|(index, option)| {
        let here = picked == Some(option.label.as_str());
        let likes = decision.recommendation.as_ref() == Some(&option.label);
        let (label, way) = (option.label.clone(), option.choice.clone());
        let name = div()
            .font_weight(FontWeight::EXTRA_BOLD)
            .child(option.label.clone());
        let line = format!("{}: {}", option.label, option.description);
        pick_card(ids::option(id, index), name, line, here, look)
            .child(pick_line(option.description.clone(), here, look))
            .when(likes, |card| {
                card.child(pick_line(words::PEC_LIKES_IT, here, look).font_weight(FontWeight::BOLD))
            })
            .on_click(cx.listener(move |view, _, _, cx| {
                view.pick(id, label.clone(), way.clone(), cx);
            }))
    });
    let answer = picked.map(str::to_owned);
    let can_decide = decide.is_some() && answer.is_some();
    let question = div()
        .id(gpui_kit::SharedString::from(ids::decision(id)))
        .role(Role::Group)
        .test_support()
        .aria_label(decision.title.clone())
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(say(
            spoken(ids::QUESTION, "agent", text.trim_end(), false),
            look,
        ))
        .children(answers)
        .when(!decision.options.is_empty(), |question| {
            question.child(
                div().pt(px(2.)).flex().justify_end().child(
                    InkButton::new(
                        gpui_kit::SharedString::from(ids::decide(id)),
                        words::USE_THIS,
                    )
                    .icon(Ink::Check)
                    .jam()
                    .disabled(!can_decide)
                    .on_click(move |_, _, cx| {
                        if let (Some(decide), Some(answer)) = (&decide, &answer) {
                            decide((id, answer.clone()), cx);
                        }
                    }),
                ),
            )
        });
    div().child(question)
}

/// The body without its leading "Context" heading.
fn context(body: &str) -> &str {
    let body = body.trim();
    body.strip_prefix("## Context")
        .map_or(body, str::trim_start)
}
