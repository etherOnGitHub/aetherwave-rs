use crate::scale::Scale;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleTransition {
    pub shared: Scale,
    pub leaving: Scale,
    pub arriving: Scale,
}

impl ScaleTransition {
    pub const fn new(source: Scale, target: Scale) -> Self {
        Self {
            shared: source.intersection(target),
            leaving: source.difference(target),
            arriving: target.difference(source),
        }
    }
}
