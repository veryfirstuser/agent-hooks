// Copyright (c) Microsoft. All rights reserved.

//! What the shared harness needs to know about this spec edition.

use super::sdk::Capability;

/// Capabilities this harness has in this edition only.
pub(crate) const EXTRA_CAPABILITIES: &[Capability] = &[Capability::SkillLoads];
