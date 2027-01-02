//! Hydration owns the original text nodes. Restore them after the CSS reveal.
use leptos::prelude::{document, set_timeout, window};
use std::{cell::RefCell, rc::Rc, time::Duration};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, Node};

type Runs = Vec<(Element, Node)>;

fn restore(runs: Runs) {
    for (span, text) in runs {
        if let Some(parent) = span.parent_node() {
            let _ = parent.replace_child(&text, &span);
        }
    }
}

fn reveal(element: &Element) -> Runs {
    let doc = document();
    let Ok(walker) = doc.create_tree_walker_with_what_to_show(element, 4) else {
        return vec![];
    };
    let mut nodes = Vec::new();
    let mut count = 0;
    while let Ok(Some(node)) = walker.next_node() {
        let text = node.node_value().unwrap_or_default();
        if !text.trim().is_empty() {
            count += text.chars().count();
            nodes.push((node, text));
        }
    }
    let step = (620. / count.max(1) as f64).min(32.);
    let mut index = 0;
    nodes
        .into_iter()
        .filter_map(|(node, text)| {
            let run = doc.create_element("span").ok()?;
            for c in text.chars() {
                if c.is_whitespace() {
                    run.append_child(&doc.create_text_node(&c.to_string()))
                        .ok()?;
                } else {
                    let letter = doc.create_element("span").ok()?;
                    letter.set_class_name("signal-letter");
                    letter
                        .set_attribute(
                            "style",
                            &format!("animation-delay:{}ms", step * index as f64),
                        )
                        .ok()?;
                    index += 1;
                    letter.set_text_content(Some(&c.to_string()));
                    run.append_child(&letter).ok()?;
                }
            }
            node.parent_node()?.replace_child(&run, &node).ok()?;
            Some((run, node))
        })
        .collect()
}

pub fn observe() {
    let reduced = window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten();
    let active = Rc::new(RefCell::new(Vec::<(Element, Rc<RefCell<Runs>>)>::new()));
    let callback = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
        for item in entries {
            let entry: IntersectionObserverEntry = item.unchecked_into();
            let el = entry.target();
            if el.id() == "hero-title" {
                let _ = el
                    .class_list()
                    .toggle_with_force("decode-reset", !entry.is_intersecting());
                continue;
            }
            let mut list = active.borrow_mut();
            if let Some(i) = list.iter().position(|(target, _)| target == &el) {
                if !entry.is_intersecting() {
                    restore(list.swap_remove(i).1.take());
                }
            } else if entry.is_intersecting() && !reduced.as_ref().is_some_and(|m| m.matches()) {
                let runs = Rc::new(RefCell::new(reveal(&el)));
                list.push((el, runs.clone()));
                // A stale timer can only restore its own run, never a later reveal.
                set_timeout(move || restore(runs.take()), Duration::from_millis(1050));
            }
        }
    });
    if let Ok(observer) = IntersectionObserver::new(callback.as_ref().unchecked_ref()) {
        if let Ok(nodes) = document().query_selector_all("#hero-title, .content-section :is(p,h2,h3), .project > span, .project a, .site-footer > span:first-child") {
            for i in 0..nodes.length() {
                if let Some(node) = nodes.item(i) { observer.observe(node.unchecked_ref()); }
            }
        }
        // One observer lives for the lifetime of this single-page document.
        callback.forget();
    }
}
