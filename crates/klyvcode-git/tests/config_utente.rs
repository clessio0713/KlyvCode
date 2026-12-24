//! Le impostazioni personali di Git valgono come nel clone, ma non guastano l'output che KlyvCode legge.
//! In un file a parte: cambia le variabili d'ambiente di tutto il processo.

use klyvcode_git::Repo;
use std::fs;

#[test]
fn personal_git_settings_apply_like_in_a_clone_without_breaking_the_output() {
    let d = std::env::temp_dir().join(format!("lc_git_cfg_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    // sistema: converte i fine riga (come Git per Windows); utente: no
    fs::write(d.join("sistema"), "[core]\n\tautocrlf = true\n").unwrap();
    fs::write(
        d.join(".gitconfig"),
        "[core]\n\tautocrlf = false\n[color]\n\tui = always\n[log]\n\tshowSignature = true\n\
         [diff]\n\tnoprefix = true\n\tmnemonicPrefix = true\n\texternal = non-esiste\n\
         [commit]\n\tgpgSign = true\n[gpg]\n\tprogram = non-esiste\n",
    )
    .unwrap();
    std::env::set_var("GIT_CONFIG_SYSTEM", d.join("sistema"));
    for k in ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_NOSYSTEM", "XDG_CONFIG_HOME"] {
        std::env::remove_var(k);
    }
    for k in ["HOME", "USERPROFILE"] {
        std::env::set_var(k, &d);
    }

    let r = Repo::init(d.join("repo")).unwrap();
    let f = r.path().join("a.txt");
    fs::write(&f, "uno\ndue\n").unwrap();
    r.add(&["a.txt"]).unwrap();
    let c = r.commit("primo", "T", "t@e.com").unwrap();
    assert_eq!(c.subject, "primo");

    fs::write(&f, "uno\ntre\n").unwrap();
    for diff in [r.diff(false).unwrap(), r.diff_file("a.txt", false).unwrap()] {
        assert!(diff.contains("\n--- a/a.txt\n+++ b/a.txt\n") && diff.contains("\n-due\n+tre"), "{diff:?}");
    }
    assert!(r.commit_diff(&c.hash, None).unwrap().contains("\n+uno\n+due"));
    assert_eq!(r.show(&c.hash, "a.txt").unwrap(), "uno\ndue\n");

    // annullare rimette il file com'era, con gli stessi fine riga
    r.discard(&["a.txt"]).unwrap();
    assert_eq!(fs::read(&f).unwrap(), b"uno\ndue\n");
    assert!(r.status().unwrap().is_empty());
    let _ = fs::remove_dir_all(&d);
}
