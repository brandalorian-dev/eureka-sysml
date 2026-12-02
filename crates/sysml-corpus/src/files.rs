// SPDX-License-Identifier: Apache-2.0
//! Which lock entries are corpus files.
//!
//! Shared by the loader (`Corpus::from_lock`) and by `build.rs`, which embeds the corpus files
//! into wasm32 builds (ADR 0010). One definition, so the two cannot disagree about which files the
//! corpus reads.

/// A file the corpus loads: a library archive or a textual model. The same rules as
/// `sysml_interchange::kpar`'s `is_library_archive` and `Language::of_path`, written out here for
/// `build.rs`, which does not depend on it; a test keeps the two equal.
pub fn is_corpus_file(path: &str) -> bool {
    path.ends_with(".kpar") || path.ends_with(".kerml") || path.ends_with(".sysml")
}

/// The folder of the XMI serialization of the standard libraries (the oracle of ADR 0009 and of
/// the lowering tests, steps 1a.6 and 1b.2).
pub const LIBRARY_XMI: &str = "SysML-v2-Release/2025-02/sysml.library.xmi/";

/// The folder of the XMI serialization of the KerML libraries.
pub const KERML_LIBRARY_XMI: &str = "SysML-v2-Release/2025-02/sysml.library.xmi/Kernel Libraries/";

/// Whether a path is the XMI serialization of a KerML library file (`.kermlx`).
pub fn is_kerml_library_xmi(path: &str) -> bool {
    path.starts_with(KERML_LIBRARY_XMI) && path.ends_with(".kermlx")
}

/// Whether a path is the XMI serialization of a SysML library file (`.sysmlx`).
pub fn is_sysml_library_xmi(path: &str) -> bool {
    path.starts_with(LIBRARY_XMI) && path.ends_with(".sysmlx")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn corpus_files() {
        assert!(is_corpus_file("normative/Systems-Library.kpar"));
        assert!(is_corpus_file("informative/ptc-25-04-31.sysml"));
        assert!(is_corpus_file("x/Base.kerml"));
        // The UUID oracle's XMI serializations are reference data, not corpus files (ADR 0009).
        assert!(!is_corpus_file(
            "SysML-v2-Release/2025-02/sysml.library.xmi/Systems Library/Parts.sysmlx"
        ));
        assert!(!is_corpus_file(
            "SysML-v2-Release/2025-02/sysml.library.xmi/Kernel Libraries/Base.kermlx"
        ));
        assert!(!is_corpus_file("normative/SysML.json"));
        assert!(!is_corpus_file(
            "KerML/OMG KerML v1.0 (formal-26-03-01).pdf"
        ));
    }

    #[test]
    fn library_xmi_files() {
        let base = "SysML-v2-Release/2025-02/sysml.library.xmi/";
        assert!(is_kerml_library_xmi(&format!(
            "{base}Kernel Libraries/Kernel Semantic Library/Base.kermlx"
        )));
        assert!(is_sysml_library_xmi(&format!(
            "{base}Systems Library/Parts.sysmlx"
        )));
        assert!(is_sysml_library_xmi(&format!(
            "{base}Domain Libraries/Quantities and Units/ISQ.sysmlx"
        )));
        assert!(!is_sysml_library_xmi(&format!(
            "{base}Kernel Libraries/Kernel Semantic Library/Base.kermlx"
        )));
        assert!(!is_kerml_library_xmi(&format!(
            "{base}Systems Library/Parts.sysmlx"
        )));
    }

    #[test]
    fn corpus_files_are_what_the_reader_reads() {
        use sysml_interchange::kpar::{is_library_archive, Language};
        for path in [
            "a.kpar", "a.kerml", "a.sysml", "a.sysmlx", "a.kermlx", "a.json", "kpar",
        ] {
            assert_eq!(
                is_corpus_file(path),
                is_library_archive(path) || Language::of_path(path).is_some(),
                "{path}"
            );
        }
    }
}
