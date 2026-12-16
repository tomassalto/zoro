// SPDX-License-Identifier: MPL-2.0
use super::{ContextLimits, Demo, HandoffError, REQUEST, Review};
use crate::context::{Item, Packet, Recipient, Scope, Turn, select_with_base};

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
        demo.selected = Some((scope, packet));
        Ok(demo)
    }

    pub fn actual_planner_input(&self) -> &str {
        self.selected
            .as_ref()
            .map_or(REQUEST, |(_, packet)| packet.text.as_str())
    }

    /// Build the reviewer input independently. Planner-only messages stay local.
    pub fn preview_selected(
        &self,
        required: &[u64],
        history: &[Item<'_>],
    ) -> Result<Packet, HandoffError> {
        let (scope, _) = self
            .selected
            .as_ref()
            .ok_or(HandoffError::ContextRequired)?;
        let base = self.review_base(self.reviewer_limit)?;
        let turn = Turn {
            scope: *scope,
            recipient: Recipient::Reviewer,
            required,
            limit: self.reviewer_limit,
        };
        select_with_base(&turn, history, &base).map_err(HandoffError::Selection)
    }

    /// Recheck the latest coordinator snapshot before the single scripted dispatch.
    pub fn handoff_selected(
        &mut self,
        required: &[u64],
        history: &[Item<'_>],
        preview: &Packet,
    ) -> Result<&Review, HandoffError> {
        let current = self.preview_selected(required, history)?;
        if &current != preview {
            return Err(HandoffError::PreviewChanged);
        }
        self.dispatch(current.text)
    }
}
