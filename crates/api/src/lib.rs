mod adapt;
mod artifact;
mod booth;
pub mod config;
mod door;
mod model;
mod oidc;
mod startup;

mod recovery {
    use plumb::cookbook::Code;

    pub(crate) const SIGNING: &str = "signing.artifact-invalid";
    pub(crate) const SUDO: &str = "bootstrap.sudo-custody";

    pub(crate) fn note(text: impl AsRef<str>, raw: &'static str) -> String {
        let code = Code::new(raw).expect("valid recovery code");
        plumb::observation::fault(raw);
        format!("{}; see: ensign cookbook {code}", text.as_ref())
    }
}

pub use adapt::lock;
pub use artifact::Artifact;
pub use booth::Booth;
pub use oidc::{Keys, provision};
pub use startup::{Berth, bootstrap, observe, observed, router, serve};

use crate::model::{Actor, App, Invite, Pass, Profile, Renew, Rescue, Source, Team, plug};
use keel::Graph;

pub fn shape() -> Graph {
    let mut graph = Graph::new();
    graph
        .plug::<Actor>()
        .plug::<Profile>()
        .plug::<Source>()
        .plug::<Pass>()
        .plug::<Invite>()
        .plug::<Rescue>()
        .plug::<Team>()
        .plug::<App>()
        .plug::<Renew>();
    plug(&mut graph);
    graph
}
