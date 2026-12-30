//! What a plugin says about itself, and what sefy makes of the answer.

use serde::{Deserialize, Serialize};

/// The protocol version this build speaks.
///
/// A plugin declaring anything else is listed but refused, with the mismatch
/// shown: an integration that silently fails to appear is indistinguishable
/// from one that was never installed.
pub const PROTOCOL_VERSION: u32 = 1;

/// Name a plugin executable must have to be discovered.
pub const PREFIX: &str = "sefy-plugin-";

/// What a plugin prints when run with `--manifest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Protocol the plugin speaks; must equal [`PROTOCOL_VERSION`] to be usable.
    pub protocol_version: u32,
    /// Short name of the transport, e.g. `github`.
    pub name: String,
    /// The plugin's own version, shown for diagnosis only.
    pub version: String,
    /// One line about what it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Operations the plugin implements.
    ///
    /// A transport that can only publish declares `push` alone; sefy then
    /// refuses `pull` on it with that reason rather than running it and
    /// interpreting the failure.
    #[serde(default)]
    pub operations: Vec<Operation>,
    /// Set by a plugin that can also delete the copy it holds.
    ///
    /// A field of its own rather than one more word in `operations`: a sefy
    /// from before it existed refuses a manifest with an operation it does not
    /// know, and a plugin that learned to delete would have stopped pushing
    /// for everybody who had not updated yet. A field it does not know, it
    /// passes over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete: Option<Deletion>,
}

impl Manifest {
    /// Everything the plugin can be asked for.
    pub fn offers(&self) -> impl Iterator<Item = Operation> + '_ {
        self.operations.iter().copied().chain(self.delete.as_ref().map(|_| Operation::Delete))
    }
}

/// What a plugin says about deleting the copy it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deletion {
    /// What a delete leaves behind at the remote, as the end of a sentence:
    /// `every version pushed so far, in the repository's history`.
    ///
    /// Said before the question is asked, because afterwards is too late for
    /// somebody who took a delete to mean gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaves: Option<String>,
}

/// What sefy can ask a transport to do.
///
/// Deliberately few. A plugin moves one opaque file to a remote and back, and
/// may be able to delete it there; every question of *what changed* is answered
/// by sefy itself, with the vault open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    /// Upload the local vault file, replacing whatever the remote holds.
    Push,
    /// Download the remote copy to a path sefy chose.
    Pull,
    /// Delete the remote copy. Offered through [`Manifest::delete`]: listed in
    /// `operations` it is as unknown here as it is to every sefy before this.
    #[serde(skip_deserializing)]
    Delete,
}

impl Operation {
    /// Name of the operation as it appears in messages and on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Pull => "pull",
            Self::Delete => "delete",
        }
    }
}

impl std::fmt::Display for Operation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A plugin found on this machine, whether or not it can be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plugin {
    /// Executable name, e.g. `sefy-plugin-github`.
    pub executable: String,
    /// Where the executable was found.
    pub path: std::path::PathBuf,
    /// `None` when the manifest could not be read; `reason` says why.
    pub manifest: Option<Manifest>,
    /// Whether sefy is willing to run it.
    pub usable: bool,
    /// Why it is unusable, phrased for the person reading `sefy plugin list`.
    pub reason: Option<String>,
}

impl Plugin {
    /// Short name from the manifest, falling back to the executable's suffix.
    ///
    /// A plugin too broken to describe itself still has to be addressable —
    /// otherwise it could not be named in the command that reports on it.
    pub fn name(&self) -> &str {
        match &self.manifest {
            Some(manifest) => &manifest.name,
            None => self.executable.strip_prefix(PREFIX).unwrap_or(&self.executable),
        }
    }

    /// Whether this is the plugin someone means when they type `name`.
    ///
    /// Either the short name from the manifest or the executable name: a
    /// plugin too broken to describe itself still has to be addressable by the
    /// person trying to work out what is wrong with it.
    pub fn answers_to(&self, name: &str) -> bool {
        self.name() == name || self.executable == name
    }

    /// Whether the plugin declares this operation.
    pub fn supports(&self, operation: Operation) -> bool {
        self.manifest.as_ref().is_some_and(|manifest| manifest.offers().any(|offered| offered == operation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_parses_with_only_its_required_fields() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0"}"#;

        let manifest: Manifest = serde_json::from_str(raw).unwrap();

        assert_eq!(manifest.protocol_version, 1);
        assert!(manifest.operations.is_empty());
    }

    #[test]
    fn operations_are_read_from_the_manifest() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0",
                      "operations":["push","pull"]}"#;

        let manifest: Manifest = serde_json::from_str(raw).unwrap();

        assert_eq!(manifest.operations, vec![Operation::Push, Operation::Pull]);
    }

    #[test]
    fn an_unknown_operation_is_refused_rather_than_guessed() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0",
                      "operations":["teleport"]}"#;

        assert!(serde_json::from_str::<Manifest>(raw).is_err());
    }

    #[test]
    fn deleting_is_offered_through_a_field_an_older_sefy_passes_over() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0","operations":["push"],
                      "delete":{"leaves":"a backup"}}"#;
        let manifest: Manifest = serde_json::from_str(raw).unwrap();
        assert_eq!(manifest.offers().collect::<Vec<_>>(), [Operation::Push, Operation::Delete]);
        assert_eq!(manifest.delete.unwrap().leaves.as_deref(), Some("a backup"));

        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0","operations":["push"],"delete":{}}"#;
        assert!(serde_json::from_str::<Manifest>(raw).unwrap().offers().any(|offered| offered == Operation::Delete));

        // Said the other way it would work here and nowhere else, so its
        // author is told on the first machine they try it on.
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0","operations":["push","delete"]}"#;
        assert!(serde_json::from_str::<Manifest>(raw).is_err());
    }

    #[test]
    fn a_plugin_without_a_manifest_is_still_named() {
        let plugin = Plugin {
            executable: "sefy-plugin-broken".into(),
            path: "/somewhere/sefy-plugin-broken".into(),
            manifest: None,
            usable: false,
            reason: Some("nope".into()),
        };

        assert_eq!(plugin.name(), "broken");
    }

    #[test]
    fn an_undeclared_operation_is_not_supported() {
        let plugin = Plugin {
            executable: "sefy-plugin-demo".into(),
            path: "/somewhere/sefy-plugin-demo".into(),
            manifest: Some(Manifest {
                protocol_version: PROTOCOL_VERSION,
                name: "demo".into(),
                version: "0.1.0".into(),
                description: None,
                operations: vec![Operation::Push],
                delete: None,
            }),
            usable: true,
            reason: None,
        };

        assert!(plugin.supports(Operation::Push));
        assert!(!plugin.supports(Operation::Pull));
        assert!(!plugin.supports(Operation::Delete));
    }
}
