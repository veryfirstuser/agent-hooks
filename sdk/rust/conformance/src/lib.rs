// Copyright (c) Microsoft. All rights reserved.

//! The conformance test kit (CTK), exercised as an external consumer of the SDK.
//!
//! One harness runs every spec edition: its sources are compiled once per edition, against
//! that edition's SDK module. `edition.rs` holds what differs between them.

// The harness sources are compiled once per edition on purpose.
#![allow(clippy::duplicate_mod)]

/// The numbered spec 0.8 CTK.
pub mod v08 {
    use agent_hooks::v08 as sdk;

    #[path = "../assert.rs"]
    mod assert;
    #[path = "../declaration.rs"]
    mod declaration;
    mod edition;
    #[path = "../harness.rs"]
    mod harness;
    #[path = "../runner.rs"]
    mod runner;
    #[path = "../scripts.rs"]
    mod scripts;
    #[path = "../vector.rs"]
    mod vector;

    use super::Result;
    pub use runner::{run_vector, Status};
    pub use vector::{load_vectors, Vector};
}

/// The working draft CTK. Advisory: conformance to the draft is never claimed.
pub mod draft {
    use agent_hooks::draft as sdk;

    #[path = "../assert.rs"]
    mod assert;
    #[path = "../declaration.rs"]
    mod declaration;
    mod edition;
    #[path = "../harness.rs"]
    mod harness;
    #[path = "../runner.rs"]
    mod runner;
    #[path = "../scripts.rs"]
    mod scripts;
    #[path = "../vector.rs"]
    mod vector;

    use super::Result;
    pub use runner::{run_vector, Status};
    pub use vector::{load_vectors, Vector};
}

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
