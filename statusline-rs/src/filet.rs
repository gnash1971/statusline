//! Segment « filet » : ce que le mod du même nom a copié dans la séance.
//!
//! Le mod « filet » de Claude Code — un plugin de hooks, hors de ce crate —
//! copie chaque fichier avant qu'un outil d'écriture ne le modifie, et publie
//! après chaque copie un petit fichier d'état par séance,
//! `<profil>\.claude\filet\statut\<session_id>.json` :
//!
//! ```json
//! { "version": 1, "session_id": "…", "copies": 3, "octets": 31744,
//!   "crees": 1, "sans_copie": 0, "maj_ms": 1791140941435 }
//! ```
//!
//! Ce module le lit et en fait le dernier compartiment de la capsule :
//! « 🛟 3 » au calme, sur l'ardoise ; « 🛟 3 · 1 sans copie » au palier
//! d'alerte quand une écriture est restée sans copie. Il se retire — aucun
//! message, aucune erreur — quand le fichier est absent, illisible, trop
//! gros, d'une autre séance ou d'une autre version du contrat.
//!
//! Ajouté le 04/10/2026, chantier « segment filet » : contenu A1, glyphe B1,
//! teinte « ardoise, ambre sur échec », tranchés sur la planche de comparaison.
//! Depuis le lot 5 du filet (même jour), le mod publie son état dès
//! l'ouverture d'une séance interactive : « 🛟 0 » dit qu'il veille, là où le
//! segment se retirait tant que rien n'était copié.
//! La lecture reçoit le profil et l'identifiant de séance en paramètres : les
//! tests ne touchent pas à l'environnement.
//!
//! Depuis le lot 13 du filet (03/12/2026), le mod republie son état toutes
//! les 30 s en séance interactive, même sans écriture, et l'annonce par un
//! champ facultatif, `"battement_s": 30` — même version du contrat, chaque
//! programme lisant l'ancien état de l'autre. Le segment surveille alors
//! `maj_ms` : trois périodes sans mise à jour, et il passe à l'alerte,
//! « 🛟 3 · muet depuis 4 min ». Un filet que le moteur a déchargé (29/11,
//! 02/12/2026) ne republie plus rien, et la capsule le disait jusque-là par un
//! compte figé. Sans `battement_s` — séance non interactive, mod antérieur —,
//! rien n'est surveillé.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::conversions::{champ, en_texte};
use crate::reglages::{
    BATTEMENTS_MANQUES_FILET, DOSSIER_STATUT_FILET, GLYPHE_FILET, LONGUEUR_MAX_SESSION,
    TAILLE_MAX_STATUT_FILET, VERSION_STATUT_FILET,
};
use crate::sortie::{attenuer, au_palier, marquer, texte_plein, Palier, Segment};

/// Ce que le segment affiche de l'état publié par le mod.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct EtatFilet {
    /// Écritures dont une copie a été prise.
    pub(crate) copies: u64,
    /// Écritures restées sans copie par échec du filet.
    pub(crate) sans_copie: u64,
    /// Minutes de silence d'un filet qui a manqué ses battements ; `None`
    /// quand il bat, ou quand son état ne promet aucun battement.
    pub(crate) muet_depuis_min: Option<i64>,
}

/// Lit le contrat du mod, version 1, pour la séance donnée, à l'instant
/// `maintenant_ms` (millisecondes Unix).
///
/// Rend `None` — et le segment se retire — pour un JSON illisible, une autre
/// version, une autre séance, ou un champ `copies` absent ou non entier. Un
/// état à zéro se lit : le mod le publie à l'ouverture de la séance, et la
/// capsule montre « 🛟 0 » (lot 5 du filet, 04/10/2026).
pub(crate) fn lire_etat(contenu: &str, session_id: &str, maintenant_ms: i64) -> Option<EtatFilet> {
    let etat: Value = serde_json::from_str(contenu).ok()?;
    if champ(&etat, "version").as_u64()? != VERSION_STATUT_FILET {
        return None;
    }
    if en_texte(champ(&etat, "session_id"))? != session_id {
        return None;
    }
    let copies = champ(&etat, "copies").as_u64()?;
    let sans_copie = champ(&etat, "sans_copie").as_u64().unwrap_or(0);
    let muet_depuis_min = silence_du_filet(&etat, maintenant_ms);
    Some(EtatFilet {
        copies,
        sans_copie,
        muet_depuis_min,
    })
}

/// Minutes de silence d'un filet qui bat et a manqué plus de
/// [`BATTEMENTS_MANQUES_FILET`] battements ; `None` sinon.
///
/// Sans `battement_s` entier positif, ou sans `maj_ms`, l'état ne promet rien
/// et rien n'est surveillé. Un `maj_ms` dans le futur (horloge reculée) vaut
/// un silence nul.
fn silence_du_filet(etat: &Value, maintenant_ms: i64) -> Option<i64> {
    let periode_s = champ(etat, "battement_s").as_i64().filter(|p| *p > 0)?;
    let maj_ms = champ(etat, "maj_ms").as_i64()?;
    let silence_ms = maintenant_ms.saturating_sub(maj_ms);
    let tolere_ms = BATTEMENTS_MANQUES_FILET
        .saturating_mul(periode_s)
        .saturating_mul(1000);
    if silence_ms <= tolere_ms {
        return None;
    }
    Some(silence_ms / 60_000)
}

/// Met l'état en forme : « 🛟 3 » au calme, glyphe en marqueur et nombre en
/// texte plein ; en ambre au palier d'alerte, que le compartiment à fond par
/// palier traduit en fond et contour d'alerte, quand une écriture est restée
/// sans copie (« 🛟 3 · 1 sans copie ») ou que le filet est muet (« 🛟 3 ·
/// muet depuis 4 min »), les deux à la suite au besoin.
pub(crate) fn formater_filet(etat: &EtatFilet) -> Segment {
    let mut alertes = Vec::new();
    if etat.sans_copie > 0 {
        alertes.push(format!("{} sans copie", etat.sans_copie));
    }
    if let Some(minutes) = etat.muet_depuis_min {
        alertes.push(format!("muet depuis {minutes} min"));
    }
    if !alertes.is_empty() {
        let alerte = |t: &str| au_palier(t, Palier::Alerte);
        let mut texte = format!(
            "{} {}",
            alerte(GLYPHE_FILET),
            alerte(&etat.copies.to_string())
        );
        for motif in &alertes {
            texte.push_str(&attenuer(" · "));
            texte.push_str(&alerte(motif));
        }
        return Segment {
            texte,
            palier: Palier::Alerte,
        };
    }
    Segment {
        texte: format!(
            "{} {}",
            marquer(GLYPHE_FILET),
            texte_plein(&etat.copies.to_string())
        ),
        palier: Palier::Aucun,
    }
}

/// Chemin du fichier d'état d'une séance sous un profil.
///
/// L'identifiant vient du payload : il n'entre dans un chemin que fait de
/// chiffres hexadécimaux et de tirets, et de longueur raisonnable — ni
/// séparateur, ni `..`, rien qui sorte du dossier d'état.
pub(crate) fn chemin_statut(profil: &Path, session_id: &str) -> Option<PathBuf> {
    let sain = !session_id.is_empty()
        && session_id.len() <= LONGUEUR_MAX_SESSION
        && session_id
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '-');
    if !sain {
        return None;
    }
    let mut chemin = profil.to_path_buf();
    for segment in DOSSIER_STATUT_FILET {
        chemin.push(segment);
    }
    chemin.push(format!("{session_id}.json"));
    Some(chemin)
}

/// Lit un fichier d'état sous son plafond de taille ; `None` s'il manque.
fn lire_fichier(chemin: &Path) -> Option<String> {
    let taille = fs::metadata(chemin).ok()?.len();
    if taille > TAILLE_MAX_STATUT_FILET {
        return None;
    }
    fs::read_to_string(chemin).ok()
}

/// Instant présent, en millisecondes Unix. Pas `temps::maintenant`, à la
/// seconde : le silence y tombait juste sous la minute ronde, et dix minutes
/// s'affichaient « 9 min » (sonde R44 du lot 13, 03/12/2026).
fn maintenant_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Produit le segment « filet » de la séance du payload, ou `None`.
///
/// `profil` est le dossier de l'utilisateur, lu par `main` dans `USERPROFILE` ;
/// sans profil ni `session_id`, le segment se retire.
pub(crate) fn segment_filet(donnees: &Value, profil: Option<&Path>) -> Option<Segment> {
    let session_id = en_texte(champ(donnees, "session_id"))?;
    let chemin = chemin_statut(profil?, &session_id)?;
    let contenu = lire_fichier(&chemin)?;
    let etat = lire_etat(&contenu, &session_id, maintenant_ms())?;
    Some(formater_filet(&etat))
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::json;

    use super::*;
    use crate::sortie::largeur_visible;

    const SEANCE: &str = "0123abcd-0000-4000-8000-000000000000";

    /// Instant fixe des lectures, en millisecondes Unix (le 03/12/2026).
    const INSTANT_MS: i64 = 1_796_300_000_000;

    fn contrat(copies: u64, sans_copie: u64) -> String {
        json!({
            "version": 1, "session_id": SEANCE, "copies": copies, "octets": 31744,
            "crees": 1, "sans_copie": sans_copie, "maj_ms": 1
        })
        .to_string()
    }

    /// Contrat d'un filet qui bat toutes les 30 s, mis à jour il y a
    /// `silence_s` secondes avant [`INSTANT_MS`].
    fn contrat_qui_bat(silence_s: i64) -> String {
        json!({
            "version": 1, "session_id": SEANCE, "copies": 3, "octets": 31744,
            "crees": 0, "sans_copie": 0, "maj_ms": INSTANT_MS - silence_s * 1000,
            "battement_s": 30
        })
        .to_string()
    }

    /// État lu au calme, sans silence.
    fn etat(copies: u64, sans_copie: u64) -> EtatFilet {
        EtatFilet {
            copies,
            sans_copie,
            muet_depuis_min: None,
        }
    }

    /// Le contrat se lit pour sa séance, état à zéro compris ; une autre
    /// séance, une autre version ou un JSON cassé retirent le segment.
    #[test]
    fn le_contrat_se_lit_pour_sa_seance_seulement() {
        assert_eq!(
            lire_etat(&contrat(3, 0), SEANCE, INSTANT_MS),
            Some(etat(3, 0))
        );
        assert_eq!(
            lire_etat(&contrat(3, 0), "ffffffff-autre", INSTANT_MS),
            None
        );
        assert_eq!(
            lire_etat(
                &contrat(3, 0).replace("\"version\":1", "\"version\":2"),
                SEANCE,
                INSTANT_MS
            ),
            None
        );
        assert_eq!(lire_etat("{ pas du json", SEANCE, INSTANT_MS), None);
        assert_eq!(
            lire_etat(&contrat(0, 0), SEANCE, INSTANT_MS),
            Some(etat(0, 0))
        );
        assert_eq!(
            lire_etat(&contrat(0, 2), SEANCE, INSTANT_MS),
            Some(etat(0, 2))
        );
    }

    /// Lot 13 : un filet qui bat n'est muet qu'au-delà de trois battements
    /// manqués (90 s à 30 s la période) ; un état sans `battement_s` ne l'est
    /// jamais, si vieux que soit son `maj_ms` ; une horloge reculée ne fait
    /// pas de silence.
    #[test]
    fn muet_au_dela_de_trois_battements_manques() {
        let lu = |silence_s| lire_etat(&contrat_qui_bat(silence_s), SEANCE, INSTANT_MS);
        assert_eq!(lu(0).map(|e| e.muet_depuis_min), Some(None));
        assert_eq!(lu(90).map(|e| e.muet_depuis_min), Some(None));
        assert_eq!(lu(91).map(|e| e.muet_depuis_min), Some(Some(1)));
        assert_eq!(lu(4 * 60 + 5).map(|e| e.muet_depuis_min), Some(Some(4)));
        assert_eq!(lu(600).map(|e| e.muet_depuis_min), Some(Some(10)));
        assert_eq!(lu(-3600).map(|e| e.muet_depuis_min), Some(None));
        // `maj_ms` vaut 1 dans `contrat` : un demi-siècle sans battement promis.
        assert_eq!(
            lire_etat(&contrat(3, 0), SEANCE, INSTANT_MS).map(|e| e.muet_depuis_min),
            Some(None)
        );
        let sans_periode = contrat_qui_bat(600).replace("\"battement_s\":30", "\"battement_s\":0");
        assert_eq!(
            lire_etat(&sans_periode, SEANCE, INSTANT_MS).map(|e| e.muet_depuis_min),
            Some(None)
        );
    }

    /// Un filet muet passe au palier d'alerte, « 🛟 3 · muet depuis 4 min » ;
    /// avec une écriture sans copie, les deux motifs se suivent.
    #[test]
    fn muet_en_alerte() {
        let muet = formater_filet(&EtatFilet {
            copies: 3,
            sans_copie: 0,
            muet_depuis_min: Some(4),
        });
        assert_eq!(muet.palier, Palier::Alerte);
        assert_eq!(
            muet.texte,
            format!(
                "{} {}{}{}",
                au_palier(GLYPHE_FILET, Palier::Alerte),
                au_palier("3", Palier::Alerte),
                attenuer(" · "),
                au_palier("muet depuis 4 min", Palier::Alerte)
            )
        );

        let les_deux = formater_filet(&EtatFilet {
            copies: 3,
            sans_copie: 1,
            muet_depuis_min: Some(2),
        });
        assert_eq!(les_deux.palier, Palier::Alerte);
        assert_eq!(
            les_deux.texte,
            format!(
                "{} {}{}{}{}{}",
                au_palier(GLYPHE_FILET, Palier::Alerte),
                au_palier("3", Palier::Alerte),
                attenuer(" · "),
                au_palier("1 sans copie", Palier::Alerte),
                attenuer(" · "),
                au_palier("muet depuis 2 min", Palier::Alerte)
            )
        );
    }

    /// Au calme, « 🛟 3 » sur l'ardoise ; sur échec, le palier d'alerte et le
    /// nombre d'écritures sans copie. Attendus composés par les mêmes briques,
    /// qui suivent la même décision `NO_COLOR` que le code.
    #[test]
    fn calme_puis_alerte() {
        let calme = formater_filet(&etat(3, 0));
        assert_eq!(calme.palier, Palier::Aucun);
        assert_eq!(
            calme.texte,
            format!("{} {}", marquer(GLYPHE_FILET), texte_plein("3"))
        );
        assert_eq!(largeur_visible(&calme.texte), 4);

        let alerte = formater_filet(&etat(3, 1));
        assert_eq!(alerte.palier, Palier::Alerte);
        assert_eq!(
            alerte.texte,
            format!(
                "{} {}{}{}",
                au_palier(GLYPHE_FILET, Palier::Alerte),
                au_palier("3", Palier::Alerte),
                attenuer(" · "),
                au_palier("1 sans copie", Palier::Alerte)
            )
        );
    }

    /// À l'ouverture de la séance, avant toute copie : « 🛟 0 » sur l'ardoise,
    /// de la largeur de « 🛟 3 ».
    #[test]
    fn zero_au_calme_des_l_ouverture() {
        let zero = formater_filet(&etat(0, 0));
        assert_eq!(zero.palier, Palier::Aucun);
        assert_eq!(
            zero.texte,
            format!("{} {}", marquer(GLYPHE_FILET), texte_plein("0"))
        );
        assert_eq!(largeur_visible(&zero.texte), 4);
    }

    /// Un identifiant qui pourrait sortir du dossier d'état n'entre pas dans un
    /// chemin.
    #[test]
    fn l_identifiant_de_seance_ne_sort_pas_du_dossier() {
        let profil = Path::new("profil");
        let chemin = chemin_statut(profil, SEANCE).expect("identifiant sain");
        assert!(chemin.ends_with(Path::new("statut").join(format!("{SEANCE}.json"))));
        assert_eq!(chemin_statut(profil, "../../x"), None);
        assert_eq!(chemin_statut(profil, "a\\b"), None);
        assert_eq!(chemin_statut(profil, ""), None);
        assert_eq!(chemin_statut(profil, &"a".repeat(65)), None);
    }

    /// De bout en bout sur un profil fictif d'un dossier temporaire : le
    /// segment paraît pour la séance du payload, se retire pour une autre et
    /// sans fichier.
    #[test]
    fn de_bout_en_bout_sur_un_profil_fictif() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let profil =
            std::env::temp_dir().join(format!("statusline-filet-{}-{unique}", std::process::id()));
        let chemin = chemin_statut(&profil, SEANCE).expect("identifiant sain");
        let dossier = chemin.parent().expect("dossier d'état");
        fs::create_dir_all(dossier).expect("dossier temporaire");
        fs::write(&chemin, contrat(2, 0)).expect("fichier d'état");

        let payload = json!({ "session_id": SEANCE });
        let segment = segment_filet(&payload, Some(&profil)).expect("segment présent");
        assert_eq!(
            segment.texte,
            format!("{} {}", marquer(GLYPHE_FILET), texte_plein("2"))
        );
        assert_eq!(
            segment_filet(&json!({ "session_id": "ffffffff" }), Some(&profil)),
            None
        );
        assert_eq!(segment_filet(&json!({}), Some(&profil)), None);
        assert_eq!(segment_filet(&payload, None), None);

        // Lot 13, à l'heure réelle : un filet qui bat et se tait depuis dix
        // minutes passe à l'alerte ; mis à jour à l'instant, il reste calme.
        let qui_bat = |silence_s: i64| {
            json!({
                "version": 1, "session_id": SEANCE, "copies": 2, "octets": 1,
                "crees": 0, "sans_copie": 0, "battement_s": 30,
                "maj_ms": maintenant_ms() - silence_s * 1000
            })
            .to_string()
        };
        fs::write(&chemin, qui_bat(600)).expect("fichier d'état muet");
        let muet = segment_filet(&payload, Some(&profil)).expect("segment présent");
        assert_eq!(muet.palier, Palier::Alerte);
        // Dix minutes pleines, pas « 9 min » : le silence se mesure à la
        // milliseconde (sonde R44, 03/12/2026).
        assert!(muet.texte.contains("muet depuis 10 min"), "{}", muet.texte);
        fs::write(&chemin, qui_bat(0)).expect("fichier d'état vivant");
        let vivant = segment_filet(&payload, Some(&profil)).expect("segment présent");
        assert_eq!(vivant.palier, Palier::Aucun);

        let _ = fs::remove_file(&chemin);
        let _ = fs::remove_dir_all(&profil);
    }
}
