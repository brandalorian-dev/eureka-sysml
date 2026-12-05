// SPDX-License-Identifier: Apache-2.0
//! Model interchange (KerML 10; PROJECT_PLAN §4). Since step 1a.11, reading project interchange
//! files ([`kpar`], KerML 10.3), from which the `sysml-libraries` build loads the standard
//! libraries. Since step 1b.5, the canonical printer of the textual notation ([`text`], KerML
//! 10.2). JSON (KerML 10.4) and XMI import join it in later steps.

pub mod kpar;
pub mod text;
