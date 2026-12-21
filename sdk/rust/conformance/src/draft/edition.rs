// Copyright (c) Microsoft. All rights reserved.

//! What the shared harness needs to know about this spec edition.

use super::sdk::{Capability, InterceptionPoint};

/// Capabilities this harness has in this edition only.
pub(crate) const EXTRA_CAPABILITIES: &[Capability] = &[Capability::SkillLoads];

/// The points around a skill load (§3), in editions that define them.
pub(crate) const SKILL_POINTS: Option<(InterceptionPoint, InterceptionPoint)> = Some((
    InterceptionPoint::PreSkillLoad,
    InterceptionPoint::PostSkillLoad,
));
