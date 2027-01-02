//! Delegated page input, only installed while the visitor has sound enabled.
use js_sys::{Object, Reflect};
use leptos::prelude::{document, request_animation_frame, window};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Element, Event, EventTarget, HtmlInputElement, MessagePort, MouseEvent, PointerEvent,
};

// Preserve the group identifiers used by the seeded audio engine.
const GROUPS: [&str; 12] = [
    ".wordmark, nav a, .skip-link",
    ".hero-content > .eyebrow, .decode, .hero-subtitle",
    ".content-section h2, .content-section .eyebrow",
    ".project h3, .project > span",
    ".project p, .body-copy",
    ".content-section a",
    ".spectrum, .infrared",
    ".site-footer > span",
    ".harmony-row:not([role]) button",
    ".harmony-row[aria-label=Root] button",
    ".harmony-row[aria-label=Mode] button",
    ".harmony input[type=range]",
];

struct Input {
    port: MessagePort,
    selector: String,
    pointer: Option<(f64, f64)>,
    held: Option<(Element, u32)>,
    entered: Option<(Element, u32)>,
    previous: Option<(Element, u32, f64)>,
    scheduled: bool,
}

impl Input {
    fn post(&self, kind: &str, fields: &[(&str, f64)]) {
        let message = Object::new();
        let _ = Reflect::set(&message, &"type".into(), &kind.into());
        for &(key, value) in fields {
            let _ = Reflect::set(&message, &key.into(), &value.into());
        }
        let _ = self.port.post_message(&message);
    }

    fn release(&mut self) {
        if self.held.take().is_some() {
            self.post("release-element", &[]);
        }
    }

    fn owner(&self, el: Element) -> Option<Element> {
        el.closest(&self.selector)
            .ok()
            .flatten()
            .filter(|t| !t.matches(":disabled").unwrap_or(true))
    }

    fn play(&mut self, target: Element, y: f64, kind: &str, time: f64) {
        let same = self.held.as_ref().is_some_and(|(el, _)| *el == target);
        if same && kind == "hover" {
            return;
        }
        let Some(group) = GROUPS
            .iter()
            .position(|s| target.matches(s).unwrap_or(false))
        else {
            return;
        };
        let index = match group {
            6 => {
                let bounds = target.get_bounding_client_rect();
                ((y - bounds.top()) * 7. / bounds.height())
                    .floor()
                    .clamp(0., 6.) as u32
            }
            11 => {
                if !matches!(kind, "input" | "enter") {
                    return;
                }
                let input: &HtmlInputElement = target.unchecked_ref();
                (input.value_as_number() / 10.).round().clamp(0., 6.) as u32
            }
            _ => {
                let Ok(nodes) = document().query_selector_all(GROUPS[group]) else {
                    return;
                };
                let Some(i) = (0..nodes.length())
                    .find(|&i| nodes.item(i).is_some_and(|n| n.is_same_node(Some(&target))))
                else {
                    return;
                };
                i
            }
        };
        // One trigger per owner or spectrum band, including rapid re-entry.
        if kind == "enter" {
            if self
                .entered
                .as_ref()
                .is_some_and(|(el, i)| *el == target && *i == index)
            {
                return;
            }
            self.entered = Some((target.clone(), index));
        }
        let hover = kind == "hover";
        if hover {
            if same && self.held.as_ref().is_some_and(|(_, i)| *i == index) {
                return;
            }
            self.held = Some((target, index));
        } else {
            if same
                || kind != "enter"
                    && self.previous.as_ref().is_some_and(|(el, i, t)| {
                        (*el == target && *i == index && time - t < 125.)
                            || (group == 11 && time - t < 65.)
                    })
            {
                return;
            }
            self.previous = Some((target, index, time));
        }
        self.post(
            if hover {
                "hover-element"
            } else {
                "play-element"
            },
            &[("group", group as f64), ("element", index as f64)],
        );
    }

    fn frame(&mut self) {
        self.scheduled = false;
        let Some(root) = document().document_element() else {
            return;
        };
        let (x, y) = self
            .pointer
            .map(|(x, y)| {
                (
                    x / root.client_width().max(1) as f64,
                    y / root.client_height().max(1) as f64,
                )
            })
            .unwrap_or((0.5, 0.5));
        let depth = window().scroll_y().unwrap_or_default()
            / (root.scroll_height() - root.client_height()).max(1) as f64;
        self.post(
            "expression",
            &[
                ("x", x.clamp(0., 1.)),
                ("y", y.clamp(0., 1.)),
                ("scroll", depth.clamp(0., 1.)),
            ],
        );
        if let Some((x, y)) = self.pointer {
            let target = document()
                .element_from_point(x as f32, y as f32)
                .and_then(|el| self.owner(el));
            match target {
                Some(link) if link.matches("a[href]").unwrap_or(false) => {
                    self.entered = None;
                    self.play(link, y, "hover", 0.);
                }
                Some(el) => {
                    self.release();
                    // Ignore motion between animated letters inside the same text.
                    if self.entered.as_ref().is_some_and(|(last, _)| *last == el)
                        && !el.matches(GROUPS[6]).unwrap_or(false)
                    {
                        return;
                    }
                    self.play(
                        el,
                        y,
                        "enter",
                        window().performance().map_or(0., |p| p.now()),
                    );
                }
                None => {
                    self.entered = None;
                    self.release();
                }
            }
        }
    }
}

pub struct Listeners {
    callback: Closure<dyn FnMut(Event)>,
    events: Vec<(EventTarget, &'static str)>,
}

impl Listeners {
    pub fn new(port: MessagePort) -> Self {
        let input = Rc::new(RefCell::new(Input {
            port,
            selector: GROUPS.join(","),
            pointer: None,
            held: None,
            entered: None,
            previous: None,
            scheduled: false,
        }));
        input.borrow_mut().frame();
        let callback = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            let mut state = input.borrow_mut();
            let kind = event.type_();
            match kind.as_str() {
                "pointerover" | "pointermove" => {
                    let pointer: &PointerEvent = event.unchecked_ref();
                    if pointer.pointer_type() == "touch" {
                        return;
                    }
                    state.pointer = Some((pointer.client_x() as f64, pointer.client_y() as f64));
                }
                "scroll" => {}
                "focusin" | "click" | "input" => {
                    let Some(target) = event
                        .target()
                        .and_then(|t| t.dyn_into().ok())
                        .and_then(|el| state.owner(el))
                    else {
                        return;
                    };
                    if kind == "focusin" && !target.matches(":focus-visible").unwrap_or(false) {
                        return;
                    }
                    let y = event
                        .dyn_ref::<MouseEvent>()
                        .map_or(0., |e| e.client_y() as f64);
                    state.play(target, y, &kind, event.time_stamp());
                    return;
                }
                "pointerout"
                    if event
                        .unchecked_ref::<PointerEvent>()
                        .related_target()
                        .is_some() =>
                {
                    return;
                }
                _ => {
                    state.pointer = None;
                    state.entered = None;
                    state.release();
                    return;
                }
            }
            if !state.scheduled {
                state.scheduled = true;
                let weak = Rc::downgrade(&input);
                request_animation_frame(move || {
                    if let Some(input) = weak.upgrade() {
                        input.borrow_mut().frame()
                    }
                });
            }
        });
        let mut events = Vec::new();
        for kind in [
            "focusin",
            "click",
            "input",
            "pointerover",
            "pointermove",
            "pointerout",
            "pointercancel",
            "visibilitychange",
            "blur",
            "scroll",
        ] {
            let target: EventTarget = if matches!(kind, "blur" | "scroll") {
                window().into()
            } else {
                document().into()
            };
            if target
                .add_event_listener_with_callback(kind, callback.as_ref().unchecked_ref())
                .is_ok()
            {
                events.push((target, kind));
            }
        }
        Self { callback, events }
    }
}

impl Drop for Listeners {
    fn drop(&mut self) {
        for (target, kind) in &self.events {
            let _ = target
                .remove_event_listener_with_callback(kind, self.callback.as_ref().unchecked_ref());
        }
    }
}
