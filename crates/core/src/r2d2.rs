//! R2-D2, the home server: what its dashboard says at `/api/smooth/ile`.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub nom: String,
    pub actuel: Option<f32>,
    pub cible: Option<f32>,
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Download {
    pub titre: String,
    pub pct: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub titre: String,
    pub retard: bool,
}

/// A page of the dashboard: a conversation or a project. `lien` is relative to the dashboard (`/#dev/clips`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lien {
    pub titre: String,
    pub lien: String,
    /// Running, or waiting for an answer.
    pub actif: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ile {
    /// When the server wrote it, in seconds.
    pub at: i64,
    /// `vacances`, `jour`, `nuit`… as the server names it.
    pub mode: String,
    pub chauffage: Vec<Room>,
    pub media_ok: bool,
    pub libre_go: Option<f32>,
    pub telechargements: Vec<Download>,
    pub taches: Vec<Task>,
    pub sessions: Vec<Lien>,
    pub projets: Vec<Lien>,
    /// What R2-D2 is doing right now, in a few words; empty when idle.
    pub travail: String,
    /// R2-D2 waits for Gustave to allow a command.
    pub accord: bool,
}

impl Ile {
    pub fn parse(json: &str) -> Option<Ile> {
        serde_json::from_str(json).ok()
    }
    /// The mean of the rooms that know their temperature.
    pub fn inside(&self) -> Option<f32> {
        let t: Vec<f32> = self.chauffage.iter().filter_map(|r| r.actuel).collect();
        (!t.is_empty()).then(|| t.iter().sum::<f32>() / t.len() as f32)
    }
    pub fn late(&self) -> usize {
        self.taches.iter().filter(|t| t.retard).count()
    }
}

/// `19,5°` in French, one decimal at most.
pub fn degrees(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    let s = if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.1}") };
    format!("{}°", s.replace('.', ","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_dashboard() {
        let j = r#"{"at":1798362179,"mode":"vacances","chauffage":[{"nom":"Chambre","actuel":17.2,"cible":16,"on":true},{"nom":"Cuisine","actuel":null,"cible":15,"on":false}],"media_ok":true,"libre_go":257,"telechargements":[{"titre":"Dune","pct":42.5}],"taches":[{"titre":"A","retard":true},{"titre":"B","retard":false}],"plus":1}"#;
        let i = Ile::parse(j).unwrap();
        assert_eq!(i.mode, "vacances");
        assert_eq!(i.chauffage.len(), 2);
        assert_eq!(i.inside(), Some(17.2));
        assert_eq!(i.telechargements[0].pct, 42.5);
        assert_eq!(i.late(), 1);
        assert_eq!(i.libre_go, Some(257.0));
        assert!(i.sessions.is_empty());
    }

    #[test]
    fn reads_the_links() {
        let j = r#"{"sessions":[{"titre":"Clips","lien":"/#chat","actif":true}],"projets":[{"titre":"Radar","lien":"/#dev/radar","actif":false}]}"#;
        let i = Ile::parse(j).unwrap();
        assert_eq!(i.sessions[0].lien, "/#chat");
        assert!(i.sessions[0].actif);
        assert_eq!(i.projets[0].titre, "Radar");
    }

    #[test]
    fn shrugs_off_the_rest() {
        assert_eq!(Ile::parse("<html>"), None);
        assert_eq!(Ile::parse("{}").unwrap(), Ile::default());
        assert_eq!(Ile::default().inside(), None);
    }

    #[test]
    fn writes_degrees() {
        assert_eq!(degrees(17.24), "17,2°");
        assert_eq!(degrees(16.0), "16°");
        assert_eq!(degrees(19.96), "20°");
    }
}
