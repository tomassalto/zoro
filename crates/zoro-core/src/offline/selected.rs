// SPDX-License-Identifier: MPL-2.0
use super::{ContextLimits, Demo, HandoffError, REQUEST, Review, ReviewProvenance, Selected};
use crate::context::{Item, Packet, Recipient, Scope, Turn, select_with_base};
use std::sync::Arc;

/// Opaque reviewer preview bound to one selected demo.
/// The private token prevents previews from another demo from being dispatched.
pub struct ReviewPreview {
    token: Arc<()>,
    scope: Scope,
    recipient: Recipient,
    packet: Packet,
}

impl std::fmt::Debug for ReviewPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReviewPreview")
            .field("scope", &self.scope)
            .field("recipient", &self.recipient)
            .field("packet", &self.packet)
            .finish_non_exhaustive()
    }
}

impl ReviewPreview {
    pub fn scope(&self) -> Scope {
        self.scope
    }

    pub fn recipient(&self) -> Recipient {
        self.recipient
    }

    pub fn packet(&self) -> &Packet {
        &self.packet
    }

    fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.token, &other.token)
            && self.scope == other.scope
            && self.recipient == other.recipient
            && self.packet == other.packet
    }
}

impl Demo {
    /// The coordinator supplies trusted metadata for this synthetic task.
    pub fn start_selected(
        log_lines: usize,
        limits: ContextLimits,
        scope: Scope,
        required: &[u64],
        history: &[Item<'_>],
    ) -> Result<Self, HandoffError> {
        let turn = Turn {
            scope,
            recipient: Recipient::Planner,
            required,
            limit: limits.planner,
        };
        let packet = select_with_base(&turn, history, REQUEST).map_err(HandoffError::Selection)?;
        let mut demo = Self::start_with_limits(log_lines, limits)?;
        demo.selected = Some(Selected {
            scope,
            packet,
            token: Arc::new(()),
        });
        Ok(demo)
    }

    pub fn actual_planner_input(&self) -> &str {
        self.selected
            .as_ref()
            .map_or(REQUEST, |selected| selected.packet.text.as_str())
    }

    /// Build the reviewer input independently. Planner-only messages stay local.
    pub fn preview_selected(
        &self,
        required: &[u64],
        history: &[Item<'_>],
    ) -> Result<ReviewPreview, HandoffError> {
        let selected = self
            .selected
            .as_ref()
            .ok_or(HandoffError::ContextRequired)?;
        let base = self.review_base(self.reviewer_limit)?;
        let turn = Turn {
            scope: selected.scope,
            recipient: Recipient::Reviewer,
            required,
            limit: self.reviewer_limit,
        };
        let packet = select_with_base(&turn, history, &base).map_err(HandoffError::Selection)?;
        Ok(ReviewPreview {
            token: Arc::clone(&selected.token),
            scope: selected.scope,
            recipient: Recipient::Reviewer,
            packet,
        })
    }

    /// Recheck the latest coordinator snapshot before the single scripted dispatch.
    pub fn handoff_selected(
        &mut self,
        required: &[u64],
        history: &[Item<'_>],
        preview: &ReviewPreview,
    ) -> Result<&Review, HandoffError> {
        let current = self.preview_selected(required, history)?;
        if !current.matches(preview) {
            return Err(HandoffError::PreviewChanged);
        }
        let provenance = self.review_provenance(required, current.packet())?;
        match (self.selected_review.as_ref(), self.completed_review()) {
            (Some(existing), Some(review)) => {
                if existing != &provenance || review.input != current.packet().text {
                    return Err(HandoffError::PreviewChanged);
                }
            }
            (None, None) => {}
            _ => return Err(HandoffError::PreviewChanged),
        }
        self.dispatch(current.packet.text)?;
        if self.selected_review.is_none() {
            self.selected_review = Some(provenance);
        }
        self.completed_review().ok_or(HandoffError::PreviewChanged)
    }

    fn review_provenance(
        &self,
        required: &[u64],
        packet: &Packet,
    ) -> Result<ReviewProvenance, HandoffError> {
        let selected = self
            .selected
            .as_ref()
            .ok_or(HandoffError::ContextRequired)?;
        Ok(ReviewProvenance::new(selected.scope, required, packet))
    }
}
